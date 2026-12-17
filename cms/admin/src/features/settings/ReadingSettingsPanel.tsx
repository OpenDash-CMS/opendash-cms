import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { queryContentEntryTable } from '../../api/content.ts';
import { EMPTY_ADMIN_LOCALE_STATE, type AdminLocaleState } from '../../api/locales.ts';
import {
  getReadingSettings,
  saveReadingSettings,
  type ReadingPageStatus,
  type ReadingSettings,
  type ReadingSettingsDraft,
} from '../../api/settings.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminButton,
  AdminPageHeader,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
import {
  DEFAULT_POSTS_PER_PAGE,
  isValidPostsPerPage,
  parsePostsPerPageInput,
  readingSettingsSnapshot,
  sameReadingSettingsDraft,
} from './readingSettingsDraft.ts';

interface Props {
  user: AuthUser | null;
  siteInstanceId: string;
  csrfToken: string | null;
  localeState?: AdminLocaleState;
  onApiError?: (error: unknown) => void;
  onDirtyChange?: (dirty: boolean) => void;
}

type PageChoice = { id: number; title: string };
type PendingDraft = { baseVersion: number; values: ReadingSettingsDraft };

// Session-memory only. Never persist a draft belonging to another site/account.
const pendingDrafts = new Map<string, PendingDraft>();

export function discardReadingDraft(siteId: string, userId: number, locale?: string): void {
  if (locale) {
    pendingDrafts.delete(`${siteId}:${userId}:${locale}`);
    return;
  }
  const prefix = `${siteId}:${userId}:`;
  for (const key of pendingDrafts.keys()) {
    if (key.startsWith(prefix)) pendingDrafts.delete(key);
  }
  pendingDrafts.delete(`${siteId}:${userId}`);
}

export function clearReadingDrafts(): void {
  pendingDrafts.clear();
}

function statusLabel(status: ReadingPageStatus): string {
  switch (status) {
    case 'published': return __('Published');
    case 'draft': return __('Page is currently a draft (public URL returns 404)');
    case 'deleted': return __('Page has been deleted (public URL returns 404)');
    case 'unconfigured': return __('No page selected');
  }
}

function pageId(value: string): number | null {
  if (value === '') return null;
  const id = Number(value);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : _x('Unable to connect to the server.', 'reading.network_error');
}

function usePageChoicesSearch(
  effectiveLocale: string | undefined,
  loadingParent: boolean,
  onError: (reason: unknown) => void,
) {
  const [search, setSearch] = useState('');
  const [choices, setChoices] = useState<PageChoice[]>([]);
  const [offset, setOffset] = useState(0);
  const [total, setTotal] = useState(0);
  const [loadingMore, setLoadingMore] = useState(false);
  const seqRef = useRef(0);
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  const seedInitial = useCallback((items: PageChoice[], totalCount: number) => {
    seqRef.current += 1;
    setChoices(items);
    setOffset(items.length);
    setTotal(totalCount);
    setLoadingMore(false);
  }, []);

  useEffect(() => {
    if (loadingParent) return;
    const serial = ++seqRef.current;
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      setLoadingMore(true);
      void queryContentEntryTable('page', {
        q: search.trim(), status: 'published', locale: effectiveLocale, sort: 'title', order: 'asc', limit: 100,
      }, controller.signal).then((page) => {
        if (controller.signal.aborted || serial !== seqRef.current) return;
        setChoices(page.items.map(({ id, title }) => ({ id, title })));
        setOffset(page.items.length);
        setTotal(page.total);
      }).catch((reason) => {
        if (!controller.signal.aborted) onErrorRef.current(reason);
      }).finally(() => {
        if (!controller.signal.aborted) setLoadingMore(false);
      });
    }, 300);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
      seqRef.current += 1;
    };
  }, [search, effectiveLocale, loadingParent]);

  const loadMore = useCallback(async () => {
    if (loadingMore || offset >= total) return;
    const serial = seqRef.current;
    setLoadingMore(true);
    try {
      const page = await queryContentEntryTable('page', {
        status: 'published', q: search.trim(), ...(effectiveLocale ? { locale: effectiveLocale } : {}),
        sort: 'title', order: 'asc', limit: 100, offset,
      });
      if (serial !== seqRef.current) return;
      setChoices((previous) => {
        const byId = new Map(previous.map((item) => [item.id, item]));
        for (const item of page.items) byId.set(item.id, { id: item.id, title: item.title });
        return Array.from(byId.values());
      });
      setOffset(offset + page.items.length);
      setTotal(page.total);
    } catch (reason) {
      if (serial === seqRef.current) onErrorRef.current(reason);
    } finally {
      if (serial === seqRef.current) setLoadingMore(false);
    }
  }, [loadingMore, offset, total, search, effectiveLocale]);

  return { search, setSearch, choices, offset, total, loadingMore, seedInitial, loadMore };
}

export function ReadingSettingsPanel({
  user, siteInstanceId, csrfToken,
  localeState = EMPTY_ADMIN_LOCALE_STATE,
  onApiError, onDirtyChange,
}: Props) {
  const { __, _x } = useI18n();
  const confirmActionMessage = useAdminConfirm();
  const actorId = user?.id ?? null;
  const defaultLocaleCode = localeState.defaultLocale?.code ?? '';
  const [activeLocale, setActiveLocale] = useState<string>(defaultLocaleCode);
  useEffect(() => {
    if (!localeState.hasMultipleLocales) { setActiveLocale(defaultLocaleCode); return; }
    if (!activeLocale || !localeState.allLocales.some((l) => l.code === activeLocale)) setActiveLocale(defaultLocaleCode);
  }, [localeState, activeLocale, defaultLocaleCode]);

  const effectiveLocale = localeState.hasMultipleLocales && activeLocale ? activeLocale : undefined;
  const draftKey = actorId === null ? null : `${siteInstanceId}:${actorId}:${effectiveLocale ?? 'default'}`;
  const [saved, setSaved] = useState<ReadingSettings | null>(null);
  const [draft, setDraft] = useState<ReadingSettingsDraft | null>(null);
  const [postsPerPageInput, setPostsPerPageInput] = useState(String(DEFAULT_POSTS_PER_PAGE));
  const [baseVersion, setBaseVersion] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [stale, setStale] = useState(false);
  const onErrorRef = useRef(onApiError);
  onErrorRef.current = onApiError;
  const onDirtyRef = useRef(onDirtyChange);
  onDirtyRef.current = onDirtyChange;
  const loadSequence = useRef(0);

  const reportPickerError = useCallback((reason: unknown) => {
    setError(errorMessage(reason));
    onErrorRef.current?.(reason);
  }, []);

  const homePicker = usePageChoicesSearch(effectiveLocale, loading, reportPickerError);
  const postsPicker = usePageChoicesSearch(effectiveLocale, loading, reportPickerError);

  const dirty = Boolean(saved && draft && !sameReadingSettingsDraft(draft, readingSettingsSnapshot(saved)));
  const dirtyByLocale = useMemo(() => {
    const map: Record<string, boolean> = {};
    if (actorId !== null) {
      const prefix = `${siteInstanceId}:${actorId}:`;
      for (const key of pendingDrafts.keys()) {
        if (key.startsWith(prefix)) {
          const code = key.slice(prefix.length);
          map[code === 'default' ? defaultLocaleCode : code] = true;
        }
      }
    }
    if (dirty && effectiveLocale) map[effectiveLocale] = true;
    return map;
  }, [actorId, siteInstanceId, defaultLocaleCode, dirty, effectiveLocale, draft]);

  useEffect(() => {
    if (draftKey && saved && draft && baseVersion !== null) {
      if (dirty) pendingDrafts.set(draftKey, { baseVersion, values: { ...draft } });
      else pendingDrafts.delete(draftKey);
    }
    const prefix = actorId === null ? null : `${siteInstanceId}:${actorId}:`;
    const anyPending = Boolean(dirty || (prefix && Array.from(pendingDrafts.keys()).some((k) => k.startsWith(prefix))));
    onDirtyRef.current?.(anyPending);
  }, [draftKey, saved, draft, baseVersion, dirty, actorId, siteInstanceId]);

  useEffect(() => () => { onDirtyRef.current?.(false); }, []);

  const load = useCallback(async (signal?: AbortSignal) => {
    if (!draftKey) return;
    const serial = ++loadSequence.current;
    setLoading(true); setError(null); setNotice(null);
    try {
      const [settings, firstPage] = await Promise.all([
        getReadingSettings(signal, effectiveLocale),
        queryContentEntryTable('page', {
          status: 'published', ...(effectiveLocale ? { locale: effectiveLocale } : {}),
          sort: 'title', order: 'asc', limit: 100, offset: 0,
        }, signal),
      ]);
      if (signal?.aborted || serial !== loadSequence.current) return;
      const pending = pendingDrafts.get(draftKey);
      const nextDraft = pending ? { ...pending.values } : readingSettingsSnapshot(settings);
      setSaved(settings);
      setDraft(nextDraft);
      setPostsPerPageInput(String(nextDraft.posts_per_page ?? settings.posts_per_page ?? DEFAULT_POSTS_PER_PAGE));
      setBaseVersion(pending?.baseVersion ?? settings.version);
      setStale(Boolean(pending && pending.baseVersion !== settings.version));
      const items = firstPage.items.map(({ id, title }) => ({ id, title }));
      homePicker.seedInitial(items, firstPage.total);
      postsPicker.seedInitial(items, firstPage.total);
    } catch (reason) {
      if (!signal?.aborted && serial === loadSequence.current) {
        setError(errorMessage(reason));
        onErrorRef.current?.(reason);
      }
    } finally {
      if (!signal?.aborted && serial === loadSequence.current) setLoading(false);
    }
  }, [draftKey, effectiveLocale, homePicker.seedInitial, postsPicker.seedInitial]);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => { controller.abort(); loadSequence.current += 1; };
  }, [load]);

  function updateDraft(next: ReadingSettingsDraft) {
    setDraft(next); setError(null); setNotice(null);
    if (draftKey && baseVersion !== null) {
      if (saved && sameReadingSettingsDraft(next, readingSettingsSnapshot(saved))) pendingDrafts.delete(draftKey);
      else pendingDrafts.set(draftKey, { baseVersion, values: { ...next } });
    }
  }

  const submitSave = useCallback(async () => {
    if (!draft || !saved || !csrfToken || baseVersion === null || saving || stale || !dirty) return;
    if (draft.homepage_page_id !== null && draft.homepage_page_id === draft.posts_page_id) {
      setError(__('The homepage and posts page must be two different pages.'));
      return;
    }
    if (!isValidPostsPerPage(draft.posts_per_page)) {
      setError(__('Items per archive page must be between 1 and 100.'));
      return;
    }
    setSaving(true); setError(null); setNotice(null);
    try {
      const settings = await saveReadingSettings(draft, baseVersion, csrfToken, effectiveLocale);
      const syncedDraft = readingSettingsSnapshot(settings);
      pendingDrafts.delete(draftKey ?? '');
      setSaved(settings);
      setDraft(syncedDraft);
      setPostsPerPageInput(String(settings.posts_per_page));
      setBaseVersion(settings.version);
      setStale(false);
      setNotice(__('Homepage and posts page saved in a single update.'));
    } catch (reason) {
      if (reason instanceof ApiClientError && reason.status === 412) {
        setStale(true);
        setError(__('Settings were updated in another session. Your selections are retained; load the latest version before saving again.'));
      } else {
        setError(errorMessage(reason));
      }
      onErrorRef.current?.(reason);
    } finally {
      setSaving(false);
    }
  }, [draft, saved, csrfToken, baseVersion, saving, stale, dirty, effectiveLocale, draftKey, __]);

  function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submitSave();
  }

  const samePageConflict = Boolean(draft && draft.homepage_page_id !== null && draft.homepage_page_id === draft.posts_page_id);
  const postsPerPageValid = Boolean(draft && isValidPostsPerPage(draft.posts_per_page));
  useAdminSaveShortcut(
    Boolean(dirty && !saving && !stale && csrfToken && !samePageConflict && postsPerPageValid && saved),
    () => { void submitSave(); },
  );

  function renderPicker(
    field: 'homepage_page_id' | 'posts_page_id',
    label: string,
    status: ReadingPageStatus,
    explanation: string,
    pickerState: ReturnType<typeof usePageChoicesSearch>,
    searchTestId: string,
    searchLabel: string,
  ) {
    if (!draft || !saved) return null;
    const selected = draft[field];
    const hasSelected = selected !== null && pickerState.choices.some((item) => item.id === selected);
    const savedId = saved[field];
    return (
      <div className={field === 'posts_page_id' ? 'max-w-3xl space-y-2.5 border-t border-zinc-200 pt-5' : 'max-w-3xl space-y-2.5'}>
        <div>
          <label htmlFor={`reading-${field}`} className="block text-sm font-medium text-zinc-900">{label}</label>
          <p className="mt-0.5 text-xs text-zinc-500">{explanation}</p>
        </div>
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-[minmax(0,1fr)_13rem]">
          <select
            id={`reading-${field}`}
            className={ADMIN_CONTROL_CLASS}
            value={selected ?? ''}
            disabled={saving || loading}
            onChange={(event) => updateDraft({ ...draft, [field]: pageId(event.target.value) })}
          >
            <option value="">{__('Not selected')}</option>
            {!hasSelected && selected !== null && (
              <option value={selected}>{__('Page #{{id}} (not in the loaded list)', { id: selected })}</option>
            )}
            {pickerState.choices.map((item) => (
              <option key={item.id} value={item.id}>{item.title || _x('(Untitled)', 'reading.untitled')} · #{item.id}</option>
            ))}
          </select>
          <input
            type="search"
            aria-label={searchLabel}
            className={ADMIN_CONTROL_CLASS}
            placeholder={__('Filter published pages…')}
            value={pickerState.search}
            disabled={saving}
            maxLength={100}
            data-testid={searchTestId}
            onChange={(event) => pickerState.setSearch(event.target.value)}
          />
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
          <p className="text-zinc-500" role="status">
            {__('Saved page status:')} <strong className="text-zinc-800">{statusLabel(status)}</strong>
            {savedId !== null ? __(' · ID {{id}}', { id: savedId }) : ''}
          </p>
          <div className="flex flex-wrap items-center gap-3">
            {pickerState.offset < pickerState.total && (
              <AdminButton variant="secondary" size="sm" disabled={pickerState.loadingMore || saving} onClick={() => void pickerState.loadMore()}>
                {pickerState.loadingMore ? __('Loading…') : __('Load more published pages ({{offset}}/{{total}})', { offset: pickerState.offset, total: pickerState.total })}
              </AdminButton>
            )}
            {selected !== null && (
              <a className="text-od-accent underline transition-colors hover:text-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent" href={`#/studio/entry/page/${selected}`}>
                {__('Edit page in Studio')}
              </a>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <section className="min-w-0 space-y-5" data-testid="reading-settings" aria-labelledby="reading-heading">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={<span id="reading-heading">{__('Homepage & reading')}</span>}
        description={__('Choose a published page to display as the homepage and another page for the blog post listing. Using a page as the posts page does not delete its existing content.')}
      />
      <LocaleTabs
        localeState={localeState}
        activeLocale={effectiveLocale ?? defaultLocaleCode}
        dirtyByLocale={dirtyByLocale}
        onSelectLocale={setActiveLocale}
        testId="reading-locale-tabs"
      />
      {loading && <p role="status" className="text-sm text-zinc-500">{__('Loading pages and current settings…')}</p>}
      {error && <AdminAlert tone="error" className="max-w-3xl">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success" className="max-w-3xl">{notice}</AdminAlert>}
      {!loading && (!saved || !draft) && <AdminButton variant="primary" onClick={() => void load()}>{__('Reload')}</AdminButton>}
      {!loading && saved && draft && (
        <form className="max-w-3xl space-y-5" onSubmit={handleSave}>
          {renderPicker('homepage_page_id', __('Homepage'), saved.homepage_status, __('The page is displayed at /; its previous URL redirects to /.'), homePicker, 'reading-page-search', __('Search published pages for homepage'))}
          {renderPicker('posts_page_id', _x('Posts page', 'reading.posts_page'), saved.posts_page_status, __('The page keeps its own URL for the post archive; its content remains stored in the database.'), postsPicker, 'reading-posts-page-search', __('Search published pages for posts page'))}
          <div className="max-w-3xl space-y-2 border-t border-zinc-200 pt-5">
            <label htmlFor="reading-posts-per-page" className="block text-sm font-medium text-zinc-900">
              {__('Items per archive page')}
            </label>
            <input
              id="reading-posts-per-page"
              type="number"
              min={1}
              max={100}
              step={1}
              className={`${ADMIN_CONTROL_CLASS} max-w-xs`}
              value={postsPerPageInput}
              disabled={saving || loading}
              onChange={(event) => {
                const raw = event.target.value;
                setPostsPerPageInput(raw);
                updateDraft({ ...draft, posts_per_page: parsePostsPerPageInput(raw) });
              }}
            />
            {!postsPerPageValid && (
              <p className="text-xs text-red-700" role="alert">{__('Items per archive page must be between 1 and 100.')}</p>
            )}
          </div>
          {stale && (
            <AdminAlert tone="warning" className="max-w-3xl space-y-2">
              <p>{__('The server version has changed. Your draft is retained.')}</p>
              <div className="flex flex-wrap gap-2">
                {saved.version === baseVersion ? (
                  <AdminButton
                    variant="secondary"
                    size="sm"
                    loading={loading}
                    disabled={saving}
                    onClick={() => void load()}
                  >
                    {__('Check latest version (keep draft)')}
                  </AdminButton>
                ) : (
                  <AdminButton
                    variant="secondary"
                    size="sm"
                    disabled={saving}
                    onClick={() => {
                      setBaseVersion(saved.version); setStale(false);
                      if (draftKey) pendingDrafts.set(draftKey, { baseVersion: saved.version, values: { ...draft } });
                    }}
                  >
                    {__('Use this draft with the latest server version ({{version}})', { version: saved.version })}
                  </AdminButton>
                )}
              </div>
            </AdminAlert>
          )}
          {samePageConflict && <AdminAlert tone="error" className="max-w-3xl">{__('The two selections must not refer to the same page.')}</AdminAlert>}
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <AdminButton type="submit" variant="primary" loading={saving} disabled={!dirty || !csrfToken || stale || samePageConflict || !postsPerPageValid}>
              {saving ? __('Saving…') : __('Save reading settings')}
            </AdminButton>
            <AdminButton variant="secondary" loading={loading} disabled={saving} onClick={() => void load()}>{__('Refresh status (keep draft)')}</AdminButton>
            {dirty && (
              <AdminButton
                variant="ghost"
                size="sm"
                disabled={saving}
                onClick={async () => {
                  if (!(await confirmActionMessage(__('Discard unsaved selections and restore the server settings currently displayed?')))) return;
                  if (draftKey) pendingDrafts.delete(draftKey);
                  const restored = readingSettingsSnapshot(saved);
                  setDraft(restored);
                  setPostsPerPageInput(String(saved.posts_per_page));
                  setBaseVersion(saved.version); setStale(false); setError(null);
                }}
              >
                {__('Discard draft')}
              </AdminButton>
            )}
            {dirty && <span className="text-xs font-medium text-amber-800" role="status">{__('Unsaved selections')}</span>}
          </div>
        </form>
      )}
    </section>
  );
}
