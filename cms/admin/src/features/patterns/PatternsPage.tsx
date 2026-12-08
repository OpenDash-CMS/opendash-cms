import { useEffect, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { importCloudTemplate, type CloudCatalogItem } from '../../api/cloudLibrary.ts';
import * as patterns from '../../api/patterns.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  AdminAlert, AdminButton, AdminPageHeader, AdminTabs, type AdminAlertTone, type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { __, _x } from '../../i18n/index.tsx';
import type { ParsedRoute } from '../../shell/router.ts';
import type { AuthUser } from '../../types.ts';
import { CloudLibraryBrowser } from '../cloud-library/CloudLibraryBrowser.tsx';
import { PatternEditorWorkspace } from './PatternEditorWorkspace.tsx';
import { PatternListTab } from './PatternListTab.tsx';
import { ThemePatternsTab } from './ThemePatternsTab.tsx';
import { downloadPatternCloudZip, parsePatternDeleteConflict } from './patternDocumentHelpers.ts';

interface Props {
  route: ParsedRoute;
  user: AuthUser | null;
  csrfToken: string | null;
  themeRevision?: number;
  onApiError: (cause: unknown, message: string) => void;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
}

type HubTabId = 'list' | 'theme' | 'cloud';
type NoticeState = { tone: AdminAlertTone; text: string; patternHash?: string | null } | null;

export function PatternsPage({
  route, user, csrfToken, themeRevision = 0, onApiError, onNavigateHash, onDirtyChange,
}: Props) {
  const confirmAction = useAdminConfirm();
  const [items, setItems] = useState<patterns.PatternRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [cloudBusySlug, setCloudBusySlug] = useState<string | null>(null);
  const [cloudRefreshSignal, setCloudRefreshSignal] = useState(0);
  const [notice, setNotice] = useState<NoticeState>(null);
  const seqRef = useRef(0);

  const isEdit = route.sub === 'edit';
  const isNew = route.sub === 'new';
  const activeTab: HubTabId = route.sub === 'cloud' ? 'cloud' : route.sub === 'theme' ? 'theme' : 'list';
  const canWrite = user?.role === 'admin' && Boolean(csrfToken);

  const loadList = () => {
    if (!user || !csrfToken) return;
    const seq = ++seqRef.current;
    setLoading(true);
    void patterns.listPatterns()
      .then(result => {
        if (seq === seqRef.current) setItems(result.items);
      })
      .catch(cause => {
        if (seq === seqRef.current) {
          setNotice({ tone: 'error', text: cause instanceof Error ? cause.message : __("Could not load patterns.") });
          onApiError(cause, __("Could not load patterns."));
        }
      })
      .finally(() => { if (seq === seqRef.current) setLoading(false); });
  };

  useEffect(() => {
    if (isNew || isEdit) return;
    onDirtyChange(false);
    setNotice(null);
    if (!user || !csrfToken || activeTab !== 'list') {
      setLoading(false);
      return;
    }
    loadList();
    return () => { seqRef.current += 1; };
  }, [route.rawHash, user?.id, user?.role, csrfToken]);

  if (isNew || isEdit) {
    return (
      <PatternEditorWorkspace
        mode={isNew ? 'new' : 'edit'}
        entryId={route.entryId}
        rawHash={route.rawHash}
        user={user}
        csrfToken={csrfToken}
        onApiError={onApiError}
        onNavigateHash={onNavigateHash}
        onDirtyChange={onDirtyChange}
      />
    );
  }

  const handleDuplicate = async (item: patterns.PatternRecord) => {
    if (!canWrite || !csrfToken || busyKey) return;
    setBusyKey(`dup:${item.id}`);
    setNotice(null);
    try {
      const copy = await patterns.duplicatePattern(item.id, csrfToken);
      setItems(prev => [copy, ...prev]);
      setNotice({
        tone: 'success',
        text: __("Duplicated “{{title}}”.", { title: item.title }),
        patternHash: `#/patterns/${copy.id}/edit`,
      });
    } catch (cause) {
      const msg = cause instanceof Error ? cause.message : __("Could not duplicate the pattern.");
      setNotice({ tone: 'error', text: msg });
      onApiError(cause, __("Could not duplicate the pattern."));
    } finally { setBusyKey(null); }
  };

  const handleExportCloudZip = async (item: patterns.PatternRecord) => {
    if (!canWrite || busyKey) return;
    setBusyKey(`export:${item.id}`);
    setNotice(null);
    try {
      await downloadPatternCloudZip(item.id, item.slug);
      setNotice({ tone: 'success', text: __("Exported Cloud package “{{slug}}”.", { slug: item.slug }) });
    } catch (cause) {
      const msg = __("Could not export Cloud package “{{slug}}”.", { slug: item.slug });
      setNotice({ tone: 'error', text: msg });
      onApiError(cause, msg);
    } finally { setBusyKey(null); }
  };

  const handleDelete = async (item: patterns.PatternRecord) => {
    if (!canWrite || !csrfToken || busyKey) return;
    if (!(await confirmAction(__("Delete pattern “{{value1}}” (#{{value2}})? This cannot be undone.", { value1: item.title, value2: item.id })))) {
      return;
    }
    setBusyKey(`delete:${item.id}`);
    setNotice(null);
    try {
      try {
        await patterns.deletePattern(item.id, item.version, csrfToken);
      } catch (cause) {
        const conflict = parsePatternDeleteConflict(cause);
        if (!conflict) throw cause;
        const rows = conflict.referencing_entries.map(ref => `#${ref.id} · ${ref.type_key} · ${ref.title}`).join('\n');
        const warning = __("The pattern is referenced by {{value1}} entries.\n{{value2}}\n\nForce delete? These pages will skip the missing pattern block.", { value1: conflict.referencing_count, value2: rows });
        if (!(await confirmAction(warning))) {
          setNotice({ tone: 'info', text: __("Keep the pattern in use.") });
          return;
        }
        await patterns.deletePattern(item.id, item.version, csrfToken, true);
      }
      setItems(prev => prev.filter(row => row.id !== item.id));
      setNotice({ tone: 'success', text: __("Deleted pattern “{{title}}”.", { title: item.title }) });
    } catch (cause) {
      const msg = cause instanceof ApiClientError && cause.status === 412
        ? __("The pattern changed (412). Reload before deleting.")
        : (cause instanceof Error ? cause.message : _x("Could not delete the pattern.", "feature.patterns"));
      setNotice({ tone: 'error', text: msg });
      onApiError(cause, _x("Could not delete the pattern.", "feature.patterns"));
    } finally { setBusyKey(null); }
  };

  const handleCloudSavePattern = async (item: CloudCatalogItem) => {
    if (!canWrite || !csrfToken || cloudBusySlug) return;
    setCloudBusySlug(item.slug);
    setNotice(null);
    try {
      const saved = await importCloudTemplate({ slug: item.slug, mode: 'save_pattern' }, csrfToken);
      if (saved.mode === 'save_pattern') {
        setNotice({
          tone: 'success',
          text: __("Saved “{{title}}” to My Patterns.", { title: saved.title }),
          patternHash: `#/patterns/${saved.pattern_id}/edit`,
        });
        setCloudRefreshSignal(v => v + 1);
      }
    } catch (cause) {
      const msg = __("Could not save pattern from Cloud Template Library.");
      setNotice({ tone: 'error', text: msg });
      onApiError(cause, msg);
    } finally { setCloudBusySlug(null); }
  };

  const handleCloudCreateDraftPage = async (item: CloudCatalogItem) => {
    if (!csrfToken || cloudBusySlug) return;
    setCloudBusySlug(item.slug);
    setNotice(null);
    try {
      const created = await importCloudTemplate({ slug: item.slug, mode: 'create_draft_page' }, csrfToken);
      if (created.mode === 'create_draft_page') onNavigateHash(created.studio_hash);
    } catch (cause) {
      const msg = __("Could not create draft page from Cloud Template Library.");
      setNotice({ tone: 'error', text: msg });
      onApiError(cause, msg);
    } finally { setCloudBusySlug(null); }
  };

  const viewTabs: AdminTabItem<HubTabId>[] = [
    { id: 'list', label: __("My patterns") },
    { id: 'theme', label: __("Theme patterns") },
    { id: 'cloud', label: __("Cloud library") },
  ];

  const pageTitle = activeTab === 'cloud'
    ? __("Cloud library")
    : activeTab === 'theme'
      ? __("Theme patterns")
      : __("Patterns");
  const pageDesc = activeTab === 'cloud'
    ? __("Cloud templates synced from OpenDash CMS. Save as a Pattern or create a draft page.")
    : activeTab === 'theme'
      ? __("Read-only patterns bundled with the active theme. Save an editable copy to My Patterns.")
      : __("Private patterns share builder layouts. Changes are reflected everywhere they are referenced.");

  return (
    <main className="min-w-0 space-y-5" data-testid="pattern-workspace">
      <AdminPageHeader
        eyebrow={`${__("Appearance")} / ${__("Patterns")}`}
        title={pageTitle}
        description={pageDesc}
        actions={canWrite ? (
          <AdminButton variant="primary" size="md" onClick={() => onNavigateHash('#/patterns/new')}>
            {__("Add pattern")}
          </AdminButton>
        ) : undefined}
      />

      <AdminTabs
        tabs={viewTabs}
        activeId={activeTab}
        onChange={next => onNavigateHash(next === 'cloud' ? '#/patterns/cloud' : next === 'theme' ? '#/patterns/theme' : '#/patterns')}
        ariaLabel={__("Pattern views")}
        idPrefix="patterns-view"
        testId="patterns-view-tabs"
        wrap
      />

      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading patterns…")}</p>}
      {notice && (
        <AdminAlert tone={notice.tone}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>{notice.text}</span>
            {notice.patternHash && (
              <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(notice.patternHash!)}>
                {__("Edit pattern")}
              </AdminButton>
            )}
          </div>
        </AdminAlert>
      )}

      {Boolean(user) && activeTab === 'list' && (
        <PatternListTab
          items={items}
          loading={loading}
          canWrite={canWrite}
          busyKey={busyKey}
          onNavigateHash={onNavigateHash}
          onDuplicate={item => void handleDuplicate(item)}
          onExportCloudZip={item => void handleExportCloudZip(item)}
          onDelete={item => void handleDelete(item)}
        />
      )}

      {Boolean(user) && activeTab === 'theme' && (
        <ThemePatternsTab
          themeRevision={themeRevision}
          canWrite={canWrite}
          csrfToken={csrfToken}
          onSavedPattern={created => setNotice({
            tone: 'success',
            text: __("Saved “{{title}}” to My Patterns.", { title: created.title }),
            patternHash: `#/patterns/${created.id}/edit`,
          })}
          onErrorNotice={msg => setNotice({ tone: 'error', text: msg })}
          onApiError={onApiError}
        />
      )}

      {Boolean(user) && activeTab === 'cloud' && (
        <CloudLibraryBrowser
          mode="admin"
          csrfToken={csrfToken}
          canSavePattern={canWrite}
          busySlug={cloudBusySlug}
          refreshSignal={cloudRefreshSignal}
          onApiError={(cause, fallback) => {
            setNotice({ tone: 'error', text: fallback });
            onApiError(cause, fallback);
          }}
          onSavePattern={item => void handleCloudSavePattern(item)}
          onCreateDraftPage={item => void handleCloudCreateDraftPage(item)}
          onNavigateHash={onNavigateHash}
        />
      )}
    </main>
  );
}
