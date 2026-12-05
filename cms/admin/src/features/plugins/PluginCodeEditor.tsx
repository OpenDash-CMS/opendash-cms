import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { __, useI18n } from '../../i18n/index.tsx';
import { ApiClientError, type TemplateDiagnostic } from '../../api/client.ts';
import type { PluginSummary } from '../../types.ts';
import {
  deletePluginFile,
  listPluginFiles,
  readPluginFile,
  reloadPluginFromDisk,
  savePluginFile,
  validatePluginDisk,
  type PluginEditorFileEntry,
} from '../../api/plugins.ts';
import type { ThemeEditorFileEntry } from '../../api/themeEditor.ts';
import { CodeEditorPane } from '../theme-editor/CodeEditorPane.tsx';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { ConfirmDialog } from '../../components/ConfirmDialog.tsx';

interface PluginCodeEditorProps {
  pluginId?: string;
  plugins: PluginSummary[];
  csrfToken: string | null;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
  onPluginsChanged: () => void;
  onApiError: (err: unknown, fallback: string) => void;
}

const asEditorEntry = (entry: PluginEditorFileEntry): ThemeEditorFileEntry => ({
  ...entry,
  preview_url: null,
});

const isEditableFolderPlugin = (plugin: PluginSummary): boolean =>
  plugin.source_origin ? plugin.source_origin === 'folder' : plugin.source_kind === 'folder';

export const PluginCodeEditor: React.FC<PluginCodeEditorProps> = ({
  pluginId,
  plugins,
  csrfToken,
  onNavigateHash,
  onDirtyChange,
  onPluginsChanged,
  onApiError,
}) => {
  const { __ } = useI18n();
  void __;

  const editablePlugins = useMemo(
    () => plugins.filter(isEditableFolderPlugin),
    [plugins],
  );
  const selectedPluginId =
    pluginId || editablePlugins[0]?.id || plugins[0]?.id || '';

  const [files, setFiles] = useState<PluginEditorFileEntry[]>([]);
  const [writablePlugin, setWritablePlugin] = useState(false);
  const [readonlyReason, setReadonlyReason] = useState<string | null>(null);
  const [pluginEnabled, setPluginEnabled] = useState(false);
  const [pluginLoaded, setPluginLoaded] = useState(false);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [savedContent, setSavedContent] = useState('');
  const [draftContent, setDraftContent] = useState('');
  const [etag, setEtag] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [reloading, setReloading] = useState(false);
  const [validating, setValidating] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [newFilePath, setNewFilePath] = useState('');
  const [errorMsg, setErrorMsg] = useState('');
  const [notice, setNotice] = useState('');
  const [conflictLatest, setConflictLatest] = useState<{ etag: string; content: string } | null>(null);
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [pendingAction, setPendingAction] = useState<{ label: string; run: () => void } | null>(null);

  const dirty = Boolean(selectedPath && draftContent !== savedContent);
  const selectedEntry = useMemo(
    () => files.find(f => f.path === selectedPath) ?? null,
    [files, selectedPath],
  );
  const onApiErrorRef = useRef(onApiError);
  onApiErrorRef.current = onApiError;

  useEffect(() => {
    onDirtyChange(dirty);
    return () => onDirtyChange(false);
  }, [dirty, onDirtyChange]);

  const reportError = useCallback((err: unknown, fallback: string) => {
    if (err instanceof ApiClientError) {
      if (err.status === 401) onApiErrorRef.current(err, fallback);
      setErrorMsg(err.message);
      return err;
    }
    const msg = err instanceof Error ? err.message : fallback;
    setErrorMsg(msg);
    return null;
  }, []);

  const openFile = useCallback(async (pid: string, path: string, knownEntry?: PluginEditorFileEntry) => {
    setErrorMsg('');
    setConflictLatest(null);
    if (knownEntry?.binary) {
      setSelectedPath(path);
      setSavedContent('');
      setDraftContent('');
      setEtag(knownEntry.etag);
      return;
    }
    const resp = await readPluginFile(pid, path);
    setSelectedPath(resp.path);
    setSavedContent(resp.content);
    setDraftContent(resp.content);
    setEtag(resp.etag);
  }, []);

  const loadPluginTree = useCallback(async (pid: string, preferredFile?: string) => {
    if (!pid) return;
    setLoading(true);
    setPluginLoaded(false);
    setErrorMsg('');
    setConflictLatest(null);
    try {
      const list = await listPluginFiles(pid);
      setFiles(list.files);
      setWritablePlugin(list.editable);
      setReadonlyReason(list.readonly_reason);
      setPluginEnabled(list.enabled);
      setPluginLoaded(true);
      const target =
        (preferredFile && list.files.find(f => f.path === preferredFile)) ??
        list.files.find(f => f.path === 'plugin.js') ??
        list.files.find(f => f.path === 'manifest.json') ??
        list.files.find(f => f.editable && !f.binary) ??
        list.files[0];
      if (target) {
        await openFile(pid, target.path, target);
      } else {
        setSelectedPath(null);
        setSavedContent('');
        setDraftContent('');
        setEtag(null);
      }
    } catch (err) {
      setFiles([]);
      setWritablePlugin(false);
      setReadonlyReason(null);
      setPluginEnabled(false);
      setSelectedPath(null);
      setSavedContent('');
      setDraftContent('');
      setEtag(null);
      setPluginLoaded(false);
      reportError(err, __('Could not load plugin files.'));
    } finally {
      setLoading(false);
    }
  }, [openFile, reportError]);

  useEffect(() => {
    if (selectedPluginId) {
      void loadPluginTree(selectedPluginId);
    } else {
      setFiles([]);
      setPluginLoaded(false);
      setSelectedPath(null);
      setSavedContent('');
      setDraftContent('');
      setEtag(null);
    }
  }, [selectedPluginId, loadPluginTree]);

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
    if (!selectedPluginId || !selectedPath || !csrfToken || saving) return;
    setSaving(true);
    setErrorMsg('');
    setNotice('');
    try {
      const res = await savePluginFile(selectedPluginId, selectedPath, draftContent, csrfToken, {
        ifMatch: overrideEtag ?? etag ?? undefined,
      });
      setSavedContent(draftContent);
      setEtag(res.etag);
      setConflictLatest(null);
      setNotice(__('Saved {{path}}.', { path: res.path }));
      const list = await listPluginFiles(selectedPluginId);
      setFiles(list.files);
      onPluginsChanged();
    } catch (err) {
      const apiErr = reportError(err, __('Could not save plugin file.'));
      if (apiErr?.status === 412 && selectedPath) {
        try {
          const latest = await readPluginFile(selectedPluginId, selectedPath);
          setConflictLatest({ etag: latest.etag, content: latest.content });
        } catch { /* ignore */ }
      }
    } finally {
      setSaving(false);
    }
  };

  const handleCreateFile = async (e: React.FormEvent) => {
    e.preventDefault();
    const rel = newFilePath.trim().replace(/^\/+/, '');
    if (!rel || !selectedPluginId || !csrfToken || saving) return;
    setSaving(true);
    setErrorMsg('');
    setNotice('');
    const starter = rel.endsWith('.json')
      ? '{}\n'
      : rel.endsWith('.html')
        ? '<div></div>\n'
        : rel.endsWith('.css')
          ? '/* plugin styles */\n'
          : '// plugin module\n';
    try {
      await savePluginFile(selectedPluginId, rel, starter, csrfToken, { ifNoneMatch: '*' });
      setNewFilePath('');
      setNotice(__('Created {{path}}.', { path: rel }));
      await loadPluginTree(selectedPluginId, rel);
      onPluginsChanged();
    } catch (err) {
      reportError(err, __('Could not create plugin file.'));
    } finally {
      setSaving(false);
    }
  };

  const handleConfirmDelete = async () => {
    if (!selectedPluginId || !selectedPath || !etag || !csrfToken || deleting) return;
    setDeleting(true);
    setErrorMsg('');
    try {
      await deletePluginFile(selectedPluginId, selectedPath, etag, csrfToken);
      setConfirmDeleteOpen(false);
      setNotice(__('Deleted {{path}}.', { path: selectedPath }));
      await loadPluginTree(selectedPluginId, 'manifest.json');
      onPluginsChanged();
    } catch (err) {
      setConfirmDeleteOpen(false);
      reportError(err, __('Could not delete plugin file.'));
    } finally {
      setDeleting(false);
    }
  };

  const handleValidate = async () => {
    if (!selectedPluginId || !csrfToken || validating) return;
    setValidating(true);
    setErrorMsg('');
    setNotice('');
    try {
      const res = await validatePluginDisk(selectedPluginId, csrfToken);
      setNotice(__('Validated plugin {{id}} ({{version}}).', { id: res.plugin_id, version: res.version }));
    } catch (err) {
      reportError(err, __('Plugin validation failed.'));
    } finally {
      setValidating(false);
    }
  };

  const handleReloadDisk = async () => {
    if (!selectedPluginId || !csrfToken || reloading) return;
    setReloading(true);
    setErrorMsg('');
    setNotice('');
    try {
      const res = await reloadPluginFromDisk(selectedPluginId, csrfToken);
      setNotice(__('Reloaded plugin {{id}} ({{version}}).', { id: res.plugin_id, version: res.version }));
      await loadPluginTree(selectedPluginId, selectedPath ?? undefined);
      onPluginsChanged();
    } catch (err) {
      reportError(err, __('Could not reload plugin from disk.'));
    } finally {
      setReloading(false);
    }
  };

  const canWriteFile = Boolean(writablePlugin && csrfToken && selectedEntry?.editable && !selectedEntry.binary);
  const canDeleteFile = Boolean(
    writablePlugin &&
      csrfToken &&
      selectedPath &&
      !['manifest.json', 'plugin.js', 'plugin.wasm'].includes(selectedPath),
  );
  const emptyDiagnostics: TemplateDiagnostic[] = [];

  return (
    <section className="min-w-0 space-y-5" data-testid="plugin-code-editor-page">
      <header>
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__('System')}</p>
        <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{__('Plugin code editor')}</h2>
      </header>
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-3">
        <div className="flex flex-wrap items-center gap-2.5">
          {editablePlugins.length > 0 && (
            <select
              aria-label={__('Select plugin')}
              value={selectedPluginId}
              data-testid="plugin-editor-select"
              onChange={e => {
                const nextId = e.target.value;
                guardDirty(() => onNavigateHash(`#/plugins/${encodeURIComponent(nextId)}/code`));
              }}
              className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus:border-od-accent focus:outline-none sm:w-auto sm:min-w-[220px]"
            >
              {editablePlugins.map(p => (
                <option key={p.id} value={p.id}>
                  {__('{{name}} ({{id}})', { name: p.name, id: p.id })}
                </option>
              ))}
            </select>
          )}
          {pluginLoaded && (
            <AdminBadge tone={pluginEnabled ? 'success' : 'neutral'}>
              {pluginEnabled ? __('Enabled') : __('Disabled')}
            </AdminBadge>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <AdminButton variant="secondary" size="sm" onClick={() => guardDirty(() => onNavigateHash('#/plugins'))}>
            {__('Back to Plugins')}
          </AdminButton>
          <AdminButton variant="secondary" size="sm" loading={validating} disabled={!pluginLoaded || !selectedPluginId || !csrfToken || saving} onClick={() => void handleValidate()} data-testid="plugin-editor-validate-btn">
            {__('Validate')}
          </AdminButton>
          <AdminButton variant="secondary" size="sm" loading={reloading} disabled={!writablePlugin || !csrfToken || saving} onClick={() => guardDirty(() => void handleReloadDisk())} data-testid="plugin-editor-reload-btn">
            {__('Reload from Disk')}
          </AdminButton>
          <AdminButton variant="danger" size="sm" loading={deleting} disabled={!canDeleteFile || saving || deleting} onClick={() => setConfirmDeleteOpen(true)} data-testid="plugin-editor-delete-btn">
            {__('Delete')}
          </AdminButton>
          <AdminButton variant="primary" size="sm" loading={saving} disabled={!canWriteFile || !dirty} onClick={() => void handleSave()} data-testid="plugin-editor-save-btn">
            {__('Save')}
          </AdminButton>
        </div>
      </div>

      {readonlyReason === 'zip_package' && (
        <AdminAlert tone="warning">{__('This plugin was installed from a ZIP archive and is read-only. Create or install a folder plugin to edit code.')}</AdminAlert>
      )}
      {readonlyReason === 'safe_mode' && (
        <AdminAlert tone="warning">{__('Safe Mode is active; plugin files cannot be modified.')}</AdminAlert>
      )}
      {errorMsg && <AdminAlert tone="error">{errorMsg}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}

      {!selectedPluginId && !loading ? (
        <div className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-8 text-center text-sm text-zinc-600">
          {__('No folder plugins found on disk.')}
        </div>
      ) : !pluginLoaded && !loading && errorMsg ? null : (
        <div className="flex flex-col gap-4 lg:flex-row">
          <aside className="flex w-full flex-col gap-2.5 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3 lg:h-[34rem] lg:w-72 lg:shrink-0">
            <div className="text-xs font-semibold uppercase tracking-wide text-zinc-600">
              {__('Plugin files')}
            </div>
            <ul className="m-0 max-h-60 list-none space-y-0.5 overflow-y-auto pl-0 pr-0.5 lg:max-h-none lg:min-h-0 lg:flex-1">
              {files.map(file => {
                const active = file.path === selectedPath;
                return (
                  <li key={file.path}>
                    <button
                      type="button"
                      data-testid={`plugin-file-${file.path}`}
                      disabled={loading || saving || deleting || reloading}
                      onClick={() => guardDirty(() => void openFile(selectedPluginId, file.path, file))}
                      className={`flex w-full items-center justify-between gap-1.5 rounded-md px-2 py-1 text-left font-mono text-xs transition-colors focus-visible:outline-2 focus-visible:outline-od-accent ${
                        active ? 'bg-od-accent/10 font-medium text-od-accent' : 'text-zinc-700 hover:bg-zinc-200/70'
                      }`}
                    >
                      <span className="truncate" title={file.path}>{file.path}{active && dirty ? ' *' : ''}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
            {writablePlugin && csrfToken && (
              <form onSubmit={e => void handleCreateFile(e)} className="space-y-2 border-t border-zinc-200 pt-2">
                <input
                  type="text"
                  value={newFilePath}
                  onChange={e => setNewFilePath(e.target.value)}
                  placeholder={__('e.g. assets/widget.css')}
                  aria-label={__('New plugin file path')}
                  data-testid="plugin-editor-new-file-input"
                  className="h-8 w-full rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-xs text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none disabled:opacity-50"
                />
                <AdminButton type="submit" variant="secondary" size="sm" disabled={!newFilePath.trim() || saving} data-testid="plugin-editor-new-file-btn">
                  {__('Add file')}
                </AdminButton>
              </form>
            )}
          </aside>
          <CodeEditorPane
            selectedPath={selectedPath}
            entry={selectedEntry ? asEditorEntry(selectedEntry) : null}
            content={draftContent}
            dirty={dirty}
            editable={canWriteFile}
            etag={etag}
            saving={saving}
            diagnostics={emptyDiagnostics}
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
        title={__('Delete plugin file')}
        description={__('Delete {{path}} from disk? This cannot be undone.', { path: selectedPath ?? '' })}
        confirmLabel={__('Delete')}
        tone="danger"
        busy={deleting}
        testId="plugin-editor-confirm-delete"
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
