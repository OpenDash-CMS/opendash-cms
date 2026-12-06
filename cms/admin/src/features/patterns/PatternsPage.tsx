import { metadataLabel } from '../../i18n/metadata.ts';
import { slugFromTitle } from '../editor/singleEditHelpers.ts';
import { AdminAlert, AdminButton, AdminTabs, type AdminTabItem } from '../../components/AdminPrimitives.tsx';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import * as patterns from '../../api/patterns.ts';
import { exportCloudPackageZip, importCloudTemplate, type CloudCatalogItem } from '../../api/cloudLibrary.ts';
import { CloudLibraryBrowser } from '../cloud-library/CloudLibraryBrowser.tsx';
import type { AuthUser } from '../../types.ts';
import type { ParsedRoute } from '../../shell/router.ts';
interface Props {
  route: ParsedRoute;
  user: AuthUser | null;
  csrfToken: string | null;
  onApiError: (cause: unknown, message: string) => void;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
}

function affectedEntries(error: unknown): patterns.PatternDeleteConflict | null {
  if (!(error instanceof ApiClientError) || error.status !== 409) return null;
  try {
    const body: unknown = JSON.parse(error.message);
    if (!body || typeof body !== 'object') return null;
    const info = body as Partial<patterns.PatternDeleteConflict>;
    return Number.isSafeInteger(info.referencing_count) && Array.isArray(info.referencing_entries)
      ? info as patterns.PatternDeleteConflict : null;
  } catch { return null; }
}

export function PatternsPage({ route, user, csrfToken, onApiError, onNavigateHash, onDirtyChange }: Props) {
  const confirmActionMessage = useAdminConfirm();
  const { __, _x } = useI18n();
  const [items, setItems] = useState<patterns.PatternRecord[]>([]);
  const [current, setCurrent] = useState<patterns.PatternRecord | null>(null);
  const [title, setTitle] = useState('');
  const [slug, setSlug] = useState('');
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [cloudBusySlug, setCloudBusySlug] = useState<string | null>(null);
  const [exportingKey, setExportingKey] = useState<string | null>(null);
  const [cloudRefreshSignal, setCloudRefreshSignal] = useState(0);
  const [savedPatternHash, setSavedPatternHash] = useState<string | null>(null);
  const [notice, setNotice] = useState('');
  const [dirty, setDirty] = useState(false);
  const dirtyRef = useRef(false);
  const ownerRef = useRef<{ id: number; role: AuthUser['role'] } | null>(null);
  const openedRouteRef = useRef(route.rawHash);
  const seqRef = useRef(0);
  const isEdit = route.sub === 'edit';
  const isNew = route.sub === 'new';
  const isCloud = route.sub === 'cloud';
  const canWrite = user?.role === 'admin' && Boolean(csrfToken);
  const markDirty = (next: boolean) => { dirtyRef.current = next; setDirty(next); onDirtyChange(next); };

  useEffect(() => {
    const seq = ++seqRef.current;
    // Quarantine the draft during 401. A same-account re-login can continue
    // editing with the original If-Match; a different account clears it.
    if (!user || !csrfToken) { setLoading(false); setSaving(false); return; }
    const sameOwner = ownerRef.current?.id === user.id && ownerRef.current?.role === user.role;
    const sameRoute = openedRouteRef.current === route.rawHash;
    ownerRef.current = { id: user.id, role: user.role };
    openedRouteRef.current = route.rawHash;
    if (sameOwner && sameRoute && dirtyRef.current) {
      setLoading(false);
      setSaving(false);
      onDirtyChange(true);
      setNotice(__("Your unsaved input was retained after reauthentication. The original version is used to check for conflicts."));
      return;
    }
    setCurrent(null); setItems([]); setTitle(''); setSlug(''); setNotice(''); setSavedPatternHash(null);
    markDirty(false);
    if (isNew || isCloud) return;
    setLoading(true);
    const request = isEdit && route.entryId ? patterns.getPattern(route.entryId) : patterns.listPatterns();
    request.then(result => {
      if (seq !== seqRef.current) return;
      if ('items' in result) setItems(result.items);
      else { setCurrent(result); setTitle(result.title); setSlug(result.slug); }
    }).catch(cause => {
      if (seq === seqRef.current) onApiError(cause, __("Could not open patterns."));
    }).finally(() => { if (seq === seqRef.current) setLoading(false); });
    return () => { seqRef.current += 1; };
  }, [route.rawHash, user?.id, user?.role, csrfToken]);

  const save = async () => {
    if (!canWrite || !csrfToken || saving || !title.trim() || !/^[a-z][a-z0-9-]{0,63}$/.test(slug)) {
      setNotice(__("A title and valid slug (lowercase letters, digits and hyphens) are required."));
      return;
    }
    const seq = seqRef.current;
    setSaving(true);
    try {
      const saved = current
        ? await patterns.updatePattern(current.id, { title: title.trim(), slug }, current.version, csrfToken)
        : await patterns.createPattern({ title: title.trim(), slug }, csrfToken);
      if (seq !== seqRef.current) return;
      setCurrent(saved);
      markDirty(false);
      setNotice(__("Pattern saved. Its layout will be updated wherever it is referenced."));
      if (!current) onNavigateHash(`#/studio/entry/pattern/${saved.id}`);
    } catch (cause) {
      if (seq !== seqRef.current) return;
      setNotice(cause instanceof ApiClientError && cause.status === 412
        ? __("The pattern changed in another session (412). Your input is retained; compare before saving again.")
        : __("Could not save the pattern. Your unsaved input has been retained."));
      onApiError(cause, __("Could not save the pattern."));
    } finally { if (seq === seqRef.current) setSaving(false); }
  };

  const remove = async () => {
    if (!current || !csrfToken || !canWrite || saving || dirty) return;
    const target = current;
    if (!(await confirmActionMessage(__("Delete pattern “{{value1}}” (#{{value2}})? This cannot be undone.", { value1: target.title, value2: target.id })))) return;
    const seq = seqRef.current;
    setSaving(true);
    try {
      try {
        await patterns.deletePattern(target.id, target.version, csrfToken);
      } catch (cause) {
        const conflict = affectedEntries(cause);
        if (!conflict) throw cause;
        const rows = conflict.referencing_entries.map(item =>
          `#${item.id} · ${item.type_key} · ${item.title}`).join('\n');
        const warning = __("The pattern is referenced by {{value1}} entries.\n{{value2}}\n\nForce delete? These pages will skip the missing pattern block.", { value1: conflict.referencing_count, value2: rows });
        if (!(await confirmActionMessage(warning))) {
          if (seq === seqRef.current) setNotice(__("Keep the pattern in use."));
          return;
        }
        await patterns.deletePattern(target.id, target.version, csrfToken, true);
      }
      if (seq === seqRef.current) { markDirty(false); onNavigateHash('#/patterns'); }
    } catch (cause) {
      if (seq !== seqRef.current) return;
      setNotice(cause instanceof ApiClientError && cause.status === 412
        ? __("The pattern changed (412). Reload before deleting.")
        : __("Could not delete the pattern; its data remains intact."));
      onApiError(cause, _x("Could not delete the pattern.", "feature.patterns"));
    } finally { if (seq === seqRef.current) setSaving(false); }
  };

  const handleCloudSavePattern = async (item: CloudCatalogItem) => {
    if (!canWrite || !csrfToken || cloudBusySlug) return;
    setCloudBusySlug(item.slug);
    setNotice('');
    setSavedPatternHash(null);
    try {
      const saved = await importCloudTemplate({ slug: item.slug, mode: 'save_pattern' }, csrfToken);
      if (saved.mode === 'save_pattern') {
        const savedTitle = saved.title;
        setSavedPatternHash(saved.studio_hash);
        setNotice(__("Saved “{{title}}” to My Patterns.", { title: savedTitle }));
        setCloudRefreshSignal(v => v + 1);
      }
    } catch (cause) {
      const msg = __("Could not save pattern from Cloud Template Library.");
      setNotice(msg);
      onApiError(cause, msg);
    } finally {
      setCloudBusySlug(null);
    }
  };

  const handleCloudCreateDraftPage = async (item: CloudCatalogItem) => {
    if (!csrfToken || cloudBusySlug) return;
    setCloudBusySlug(item.slug);
    setNotice('');
    setSavedPatternHash(null);
    try {
      const created = await importCloudTemplate({ slug: item.slug, mode: 'create_draft_page' }, csrfToken);
      if (created.mode === 'create_draft_page') {
        onNavigateHash(created.studio_hash);
      }
    } catch (cause) {
      const msg = __("Could not create draft page from Cloud Template Library.");
      setNotice(msg);
      onApiError(cause, msg);
    } finally {
      setCloudBusySlug(null);
    }
  };

  const handleExportCloudZip = async (id: number, slugValue: string) => {
    if (!canWrite || exportingKey) return;
    setExportingKey(`pattern:${id}`);
    setNotice('');
    setSavedPatternHash(null);
    try {
      const blob = await exportCloudPackageZip('pattern', id);
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = `${slugValue}-cloud-package.zip`;
      document.body.appendChild(anchor);
      anchor.click();
      anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setNotice(__("Exported Cloud package “{{slug}}”.", { slug: slugValue }));
    } catch (cause) {
      const msg = __("Could not export Cloud package “{{slug}}”.", { slug: slugValue });
      setNotice(msg);
      onApiError(cause, msg);
    } finally {
      setExportingKey(null);
    }
  };

  const viewTabs: AdminTabItem<'list' | 'cloud'>[] = [
    { id: 'list', label: __("My patterns") },
    { id: 'cloud', label: __("Cloud library") },
  ];

  return <main className="od-admin-card min-w-0 space-y-5" data-testid="pattern-workspace">
    <header className="flex flex-wrap items-center justify-between gap-3">
      <div>
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">{__("Appearance")} / {__("Patterns")}</p>
        <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{isNew ? _x("Create pattern", "feature.patterns") : isEdit ? __("Edit pattern") : isCloud ? __("Cloud library") : __("Patterns")}</h2>
        <p className="mt-1 text-sm text-zinc-600">{isCloud ? __("Cloud templates synced from OpenDash CMS. Save as a Pattern or create a draft page.") : __("Private patterns share builder layouts. Changes are reflected everywhere they are referenced.")}</p>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {(isEdit || isNew) && <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/patterns')}>{__("All patterns")}</AdminButton>}
        {!isEdit && !isNew && canWrite && <AdminButton variant="primary" size="md" onClick={() => onNavigateHash('#/patterns/new')}>{__("Add pattern")}</AdminButton>}
      </div>
    </header>
    {!isEdit && !isNew && (
      <AdminTabs
        tabs={viewTabs}
        activeId={isCloud ? 'cloud' : 'list'}
        onChange={next => onNavigateHash(next === 'cloud' ? '#/patterns/cloud' : '#/patterns')}
        ariaLabel={__("Pattern views")}
        idPrefix="patterns-view"
        testId="patterns-view-tabs"
        wrap
      />
    )}
    {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading patterns…")}</p>}
    {notice && (
      <AdminAlert tone={savedPatternHash ? 'success' : 'info'}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span>{notice}</span>
          {savedPatternHash && (
            <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(savedPatternHash)}>
              {__("Open pattern")}
            </AdminButton>
          )}
        </div>
      </AdminAlert>
    )}
    {isCloud && (
      <CloudLibraryBrowser
        mode="admin"
        csrfToken={csrfToken}
        canSavePattern={canWrite}
        busySlug={cloudBusySlug}
        refreshSignal={cloudRefreshSignal}
        onApiError={(cause, fallback) => {
          setNotice(fallback);
          onApiError(cause, fallback);
        }}
        onSavePattern={item => void handleCloudSavePattern(item)}
        onCreateDraftPage={item => void handleCloudCreateDraftPage(item)}
        onNavigateHash={onNavigateHash}
      />
    )}
    {!isEdit && !isNew && !isCloud && <>
      {items.length > 0 && <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white"><table className="w-full min-w-[600px] table-auto text-left text-xs">
        <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600"><tr><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("ID")}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("Title")}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("Slug")}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5">{__("In use")}</th><th scope="col" className="whitespace-nowrap px-3 py-2.5 text-right">{__("Actions")}</th></tr></thead>
        <tbody className="divide-y divide-zinc-100">{items.map(item => <tr key={item.id} className="hover:bg-zinc-50/60">
          <td className="whitespace-nowrap px-3 py-2.5 font-mono text-zinc-600">#{item.id}</td>
          <td className="px-3 py-2.5 font-medium text-zinc-900">{metadataLabel(item, 'title', item.title)}</td>
          <td className="px-3 py-2.5 font-mono text-zinc-600">{item.slug}</td>
          <td className="whitespace-nowrap px-3 py-2.5 text-zinc-700">{__("{{count}} entries", { count: item.referencing_count })}</td>
          <td className="px-3 py-2.5 text-right">
            <div className="inline-flex flex-wrap items-center justify-end gap-2">
              {canWrite && (
                <AdminButton
                  variant="secondary"
                  size="sm"
                  loading={exportingKey === `pattern:${item.id}`}
                  disabled={Boolean(exportingKey)}
                  onClick={() => void handleExportCloudZip(item.id, item.slug)}
                >
                  {exportingKey === `pattern:${item.id}` ? __("Exporting…") : __("Export Cloud ZIP")}
                </AdminButton>
              )}
              <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(`#/patterns/${item.id}/edit`)}>{__("View pattern")}</AdminButton>
            </div>
          </td>
        </tr>)}</tbody>
      </table></div>}
      {!items.length && !loading && <p className="rounded-xl border border-dashed border-zinc-300 bg-zinc-50/40 p-6 text-center text-sm text-zinc-500">{__("No patterns yet. Create a pattern to reuse in the builder.")}</p>}
    </>}
    {(isNew || isEdit) && <form className="space-y-4 rounded-xl border border-zinc-200 bg-zinc-50/40 p-4 sm:p-5" onSubmit={event => { event.preventDefault(); void save(); }}>
      <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700"><span>{__("Pattern title")}</span><input aria-label={__("Pattern title")} className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50" maxLength={200} value={title}
          onChange={event => { setTitle(event.target.value); if (isNew) { const base = slugFromTitle(event.target.value); setSlug(/^[a-z]/.test(base) ? base : `pattern-${base}`); } markDirty(true); }} required disabled={!canWrite} />
      </label>
      {!isNew && <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700"><span>{__("Private slug")}</span><input aria-label={__("Pattern slug")} className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 font-mono text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50" maxLength={64} value={slug}
          onChange={event => { setSlug(event.target.value); markDirty(true); }} required disabled={!canWrite} />
      </label>}
      {current && <p className="text-xs text-zinc-600">{__("Pattern #{{id}} · version v{{version}} · {{count}} entries using this pattern · no public URL", { id: current.id, version: current.version, count: current.referencing_count })}</p>}
      <div className="flex flex-wrap gap-2">
        {canWrite && <AdminButton type="submit" variant="primary" size="md" loading={saving} disabled={isEdit && !dirty}>{saving ? __("Saving…") : isNew ? __("Create & open in Studio") : __("Save pattern")}</AdminButton>}
        {current && canWrite && <AdminButton variant="secondary" size="md"
          onClick={() => onNavigateHash(`#/studio/entry/pattern/${current.id}`)}>{__("Open pattern builder")}</AdminButton>}
        {current && canWrite && <AdminButton variant="secondary" size="md"
          loading={exportingKey === `pattern:${current.id}`}
          disabled={Boolean(exportingKey)}
          onClick={() => void handleExportCloudZip(current.id, current.slug)}>{exportingKey === `pattern:${current.id}` ? __("Exporting…") : __("Export Cloud ZIP")}</AdminButton>}
        {current && canWrite && <AdminButton variant="danger" size="md" disabled={saving || dirty}
          onClick={() => void remove()}>{__("Delete pattern")}</AdminButton>}
      </div>
      {dirty && current && <p className="text-xs text-amber-800">{__("Save or discard metadata changes before deleting the pattern.")}</p>}
    </form>}
  </main>;
}
