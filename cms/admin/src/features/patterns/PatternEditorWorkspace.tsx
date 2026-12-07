import { useEffect, useRef, useState } from 'react';
import * as builder from '../../api/builder.ts';
import { ApiClientError } from '../../api/client.ts';
import * as patterns from '../../api/patterns.ts';
import { useUnfilteredHtmlEnabled } from '../../auth/unfilteredHtmlContext.tsx';
import { EMPTY_DOCUMENT, type BuilderDocument } from '../../builder/document.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import {
  ADMIN_CONTROL_CLASS, AdminAlert, AdminButton, AdminPageHeader, type AdminAlertTone,
} from '../../components/AdminPrimitives.tsx';
import { __, _x } from '../../i18n/index.tsx';
import type { AuthUser, BlockCatalogItemDto } from '../../types.ts';
import { slugFromTitle } from '../editor/singleEditHelpers.ts';
import { useEditorSaveShortcut } from '../editor/useEditorSaveShortcut.ts';
import { PatternContentSection, type PatternEditorTabId } from './PatternContentSection.tsx';
import { PatternEditorSidebar } from './PatternEditorSidebar.tsx';
import {
  buildInlinePatternDocument, detectInlinePatternMode, downloadPatternCloudZip,
  extractInlineSourceText, parsePatternDeleteConflict, slugFromThemePatternKey,
  summarizePatternBlocks, validatePatternBuilderJson,
} from './patternDocumentHelpers.ts';

interface PatternEditorWorkspaceProps {
  mode: 'new' | 'edit';
  entryId?: number;
  rawHash: string;
  user: AuthUser | null;
  csrfToken: string | null;
  onApiError: (cause: unknown, message: string) => void;
  onNavigateHash: (hash: string) => void;
  onDirtyChange: (dirty: boolean) => void;
}

type BannerState = { tone: AdminAlertTone; text: string } | null;

const SLUG_RE = /^[a-z][a-z0-9-]{0,63}$/;

function derivePatternSlug(rawTitle: string): string {
  const base = slugFromTitle(rawTitle);
  if (!base) return '';
  return /^[a-z]/.test(base) ? base : `pattern-${base}`.slice(0, 64).replace(/-+$/, '');
}

export function PatternEditorWorkspace({
  mode, entryId, rawHash, user, csrfToken, onApiError, onNavigateHash, onDirtyChange,
}: PatternEditorWorkspaceProps) {
  const isNew = mode === 'new';
  const confirmAction = useAdminConfirm();
  const unfilteredHtmlEnabled = useUnfilteredHtmlEnabled();
  const canWrite = user?.role === 'admin' && Boolean(csrfToken);

  const [current, setCurrent] = useState<patterns.PatternRecord | null>(null);
  const [catalog, setCatalog] = useState<BlockCatalogItemDto[]>([]);
  const [themeCatalog, setThemeCatalog] = useState<patterns.ThemePatternItem[]>([]);
  const [selectedThemeKey, setSelectedThemeKey] = useState('');
  const [loadingStarter, setLoadingStarter] = useState(false);

  const [title, setTitle] = useState('');
  const [slug, setSlug] = useState('');
  const [slugTouched, setSlugTouched] = useState(false);
  const [activeTab, setActiveTab] = useState<PatternEditorTabId>('content');
  const [inlineBlockKind, setInlineBlockKind] = useState<'core/html' | 'core/text'>(() => (
    unfilteredHtmlEnabled ? 'core/html' : 'core/text'
  ));
  const [inlineText, setInlineText] = useState('');
  const [jsonText, setJsonText] = useState(() => JSON.stringify(EMPTY_DOCUMENT, null, 2));
  const [parsedDoc, setParsedDoc] = useState<BuilderDocument | null>(EMPTY_DOCUMENT);
  const [jsonError, setJsonError] = useState<string | null>(null);

  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [duplicating, setDuplicating] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [conflict412, setConflict412] = useState(false);
  const [banner, setBanner] = useState<BannerState>(null);
  const [reloadNonce, setReloadNonce] = useState(0);

  const savedMetaRef = useRef({ title: '', slug: '' });
  const savedDocRef = useRef<BuilderDocument>(EMPTY_DOCUMENT);
  const savedJsonRef = useRef(JSON.stringify(EMPTY_DOCUMENT, null, 2));
  const dirtyRef = useRef(false);
  const ownerRef = useRef<{ id: number; role: AuthUser['role'] } | null>(null);
  const routeRef = useRef(rawHash);
  const seqRef = useRef(0);
  const forceReloadRef = useRef(false);

  const applyDocumentState = (doc: BuilderDocument, nextCatalog: BlockCatalogItemDto[]) => {
    const formatted = JSON.stringify(doc, null, 2);
    setParsedDoc(doc);
    setJsonText(formatted);
    setJsonError(null);
    const detected = detectInlinePatternMode(doc);
    setInlineText(extractInlineSourceText(doc));
    if (detected === 'text') setInlineBlockKind('core/text');
    else if (detected === 'html') setInlineBlockKind('core/html');
    else setInlineBlockKind(unfilteredHtmlEnabled ? 'core/html' : 'core/text');
    const validated = validatePatternBuilderJson(formatted, nextCatalog);
    if (validated.error) setJsonError(validated.error);
  };

  useEffect(() => {
    const seq = ++seqRef.current;
    if (!user || !csrfToken) { setLoading(false); setSaving(false); return; }
    const sameOwner = ownerRef.current?.id === user.id && ownerRef.current?.role === user.role;
    const sameRoute = routeRef.current === rawHash;
    ownerRef.current = { id: user.id, role: user.role };
    routeRef.current = rawHash;
    const forceReload = forceReloadRef.current;
    forceReloadRef.current = false;
    if (!forceReload && sameOwner && sameRoute && dirtyRef.current) {
      setLoading(false);
      setSaving(false);
      onDirtyChange(true);
      setBanner({
        tone: 'info',
        text: __("Your unsaved input was retained after reauthentication. The original version is used to check for conflicts."),
      });
      return;
    }

    const controller = new AbortController();
    setBanner(null);
    setConflict412(false);
    setSelectedThemeKey('');
    if (isNew) {
      setCurrent(null);
      setTitle('');
      setSlug('');
      setSlugTouched(false);
      setActiveTab('content');
      savedMetaRef.current = { title: '', slug: '' };
      savedDocRef.current = EMPTY_DOCUMENT;
      savedJsonRef.current = JSON.stringify(EMPTY_DOCUMENT, null, 2);
      applyDocumentState(EMPTY_DOCUMENT, []);
      dirtyRef.current = false;
      onDirtyChange(false);
      void Promise.all([
        builder.getBlockSchemas().catch(() => [] as BlockCatalogItemDto[]),
        patterns.listThemePatterns('all', '', controller.signal).catch(() => ({ categories: [], items: [] })),
      ]).then(([schemas, themeRes]) => {
        if (controller.signal.aborted || seq !== seqRef.current) return;
        setCatalog(schemas);
        setThemeCatalog(themeRes.items);
      });
      return () => { controller.abort(); seqRef.current += 1; };
    }

    if (!entryId) {
      setBanner({ tone: 'error', text: __("Invalid pattern ID.") });
      return;
    }
    setLoading(true);
    void Promise.all([
      patterns.getPattern(entryId),
      builder.getEntryBuilder('pattern', entryId),
      builder.getBlockSchemas().catch(() => [] as BlockCatalogItemDto[]),
    ]).then(async ([patRes, bldRes, schemas]) => {
      if (controller.signal.aborted || seq !== seqRef.current) return;
      let pat = patRes;
      let bld = bldRes;
      if (pat.version !== bld.version) {
        if (pat.version < bld.version) pat = await patterns.getPattern(entryId);
        else bld = await builder.getEntryBuilder('pattern', entryId);
      }
      if (controller.signal.aborted || seq !== seqRef.current) return;
      const doc = bld.document ?? EMPTY_DOCUMENT;
      savedMetaRef.current = { title: pat.title, slug: pat.slug };
      savedDocRef.current = doc;
      savedJsonRef.current = JSON.stringify(doc, null, 2);
      setCurrent(pat);
      setTitle(pat.title);
      setSlug(pat.slug);
      setSlugTouched(true);
      setCatalog(schemas);
      applyDocumentState(doc, schemas);
      dirtyRef.current = false;
      onDirtyChange(false);
    }).catch(cause => {
      if (controller.signal.aborted || seq !== seqRef.current) return;
      const msg = cause instanceof Error ? cause.message : __("Could not open patterns.");
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, __("Could not open patterns."));
    }).finally(() => { if (seq === seqRef.current) setLoading(false); });

    return () => { controller.abort(); seqRef.current += 1; };
  }, [rawHash, user?.id, user?.role, csrfToken, reloadNonce]);

  const metaDirty = isNew
    ? Boolean(title.trim() || slug.trim())
    : title.trim() !== savedMetaRef.current.title || slug !== savedMetaRef.current.slug;
  const docDirty = parsedDoc
    ? JSON.stringify(parsedDoc) !== JSON.stringify(savedDocRef.current)
    : jsonText !== savedJsonRef.current;
  const dirty = metaDirty || docDirty;

  useEffect(() => {
    dirtyRef.current = dirty;
    onDirtyChange(dirty);
  }, [dirty, onDirtyChange]);

  const inlineMode = detectInlinePatternMode(parsedDoc);
  const blockSummary = inlineMode === 'complex' && parsedDoc ? summarizePatternBlocks(parsedDoc, catalog) : [];

  const handleInlineTextChange = (nextText: string) => {
    setInlineText(nextText);
    const nextDoc = buildInlinePatternDocument(parsedDoc ?? EMPTY_DOCUMENT, inlineBlockKind, nextText);
    setParsedDoc(nextDoc);
    setJsonText(JSON.stringify(nextDoc, null, 2));
    setJsonError(null);
  };

  const handleKindChange = (nextKind: 'core/html' | 'core/text') => {
    setInlineBlockKind(nextKind);
    if (inlineMode === 'empty' && inlineText.trim()) {
      const nextDoc = buildInlinePatternDocument(EMPTY_DOCUMENT, nextKind, inlineText);
      setParsedDoc(nextDoc);
      setJsonText(JSON.stringify(nextDoc, null, 2));
      setJsonError(null);
    }
  };

  const handleJsonChange = (nextRaw: string) => {
    setJsonText(nextRaw);
    const res = validatePatternBuilderJson(nextRaw, catalog);
    if (res.document) {
      setParsedDoc(res.document);
      setJsonError(null);
      const nextMode = detectInlinePatternMode(res.document);
      if (nextMode !== 'complex') {
        setInlineText(extractInlineSourceText(res.document));
        if (nextMode === 'text' || nextMode === 'html') setInlineBlockKind(`core/${nextMode}`);
      }
    } else {
      setParsedDoc(null);
      setJsonError(res.error);
    }
  };

  const formatJson = () => {
    const res = validatePatternBuilderJson(jsonText, catalog);
    if (res.document) {
      setParsedDoc(res.document);
      setJsonText(JSON.stringify(res.document, null, 2));
      setJsonError(null);
    } else {
      setJsonError(res.error);
    }
  };

  const applyThemeStarter = async (themeKey: string) => {
    if (!themeKey || loadingStarter) return;
    if (docDirty && !(await confirmAction(__("Replace the current starter content with this theme pattern?")))) return;
    setLoadingStarter(true);
    setBanner(null);
    try {
      const tpl = await patterns.getThemePattern(themeKey);
      setSelectedThemeKey(themeKey);
      applyDocumentState(tpl.document, catalog);
      if (!title.trim()) {
        setTitle(tpl.title);
        if (!slugTouched) setSlug(slugFromThemePatternKey(tpl.key));
      }
      setBanner({ tone: 'info', text: __("Loaded “{{title}}” as starter layout.", { title: tpl.title }) });
    } catch (cause) {
      const msg = cause instanceof Error ? cause.message : __("Could not load theme pattern.");
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, __("Could not load theme pattern."));
    } finally { setLoadingStarter(false); }
  };

  const validateBeforeSubmit = (): BuilderDocument | null => {
    const cleanTitle = title.trim();
    if (!cleanTitle || cleanTitle.length > 200) {
      setBanner({ tone: 'error', text: __("A title (1–200 characters) is required.") });
      return null;
    }
    if (!SLUG_RE.test(slug)) {
      setBanner({ tone: 'error', text: __("A valid slug (lowercase letters, digits and hyphens, starting with a letter) is required.") });
      return null;
    }
    const res = validatePatternBuilderJson(jsonText, catalog);
    if (!res.document) {
      setJsonError(res.error);
      setBanner({ tone: 'error', text: res.error });
      return null;
    }
    return res.document;
  };

  const createNew = async (openInStudio: boolean) => {
    if (!canWrite || !csrfToken || saving) return;
    const validDoc = validateBeforeSubmit();
    if (!validDoc) return;
    const seq = seqRef.current;
    setSaving(true);
    setBanner(null);
    try {
      const created = await patterns.createPattern({
        title: title.trim(),
        slug,
        ...(validDoc.blocks.length > 0 ? { document: validDoc } : {}),
      }, csrfToken);
      if (seq !== seqRef.current) return;
      dirtyRef.current = false;
      onDirtyChange(false);
      onNavigateHash(openInStudio ? `#/studio/entry/pattern/${created.id}` : `#/patterns/${created.id}/edit`);
    } catch (cause) {
      if (seq !== seqRef.current) return;
      const msg = cause instanceof ApiClientError && cause.status === 409
        ? __("A pattern with this slug already exists. Choose another Private slug below.")
        : (cause instanceof Error ? cause.message : __("Could not create the pattern."));
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, __("Could not create the pattern."));
    } finally { if (seq === seqRef.current) setSaving(false); }
  };

  const saveEdit = async () => {
    if (!current || !canWrite || !csrfToken || saving) return;
    const validDoc = validateBeforeSubmit();
    if (!validDoc) return;
    const seq = seqRef.current;
    setSaving(true);
    setBanner(null);
    setConflict412(false);
    try {
      let workingVersion = current.version;
      let latestRecord = current;
      if (metaDirty) {
        latestRecord = await patterns.updatePattern(current.id, { title: title.trim(), slug }, workingVersion, csrfToken);
        if (seq !== seqRef.current) return;
        workingVersion = latestRecord.version;
        savedMetaRef.current = { title: latestRecord.title, slug: latestRecord.slug };
        setCurrent(latestRecord);
      }
      if (docDirty) {
        const savedBuilder = await builder.saveEntryBuilder('pattern', current.id, validDoc, workingVersion, csrfToken);
        if (seq !== seqRef.current) return;
        const committed = savedBuilder.document ?? validDoc;
        savedDocRef.current = committed;
        savedJsonRef.current = JSON.stringify(committed, null, 2);
        setCurrent({ ...latestRecord, version: savedBuilder.version, updated_at: savedBuilder.updated_at });
        applyDocumentState(committed, catalog);
      }
      setBanner({ tone: 'success', text: __("Pattern saved. Its layout will be updated everywhere it is referenced.") });
    } catch (cause) {
      if (seq !== seqRef.current) return;
      const is412 = cause instanceof ApiClientError && cause.status === 412;
      setConflict412(is412);
      const msg = is412
        ? __("The pattern changed in another session (412). Your input is retained; reload the latest version before saving again.")
        : (cause instanceof Error ? cause.message : __("Could not save the pattern."));
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, __("Could not save the pattern."));
    } finally { if (seq === seqRef.current) setSaving(false); }
  };

  useEditorSaveShortcut(saving, () => {
    if (isNew) void createNew(false);
    else void saveEdit();
  });

  const discardChanges = async () => {
    if (!dirty || saving) return;
    if (!(await confirmAction(__("Discard unsaved changes to this pattern?")))) return;
    setTitle(savedMetaRef.current.title);
    setSlug(savedMetaRef.current.slug);
    setConflict412(false);
    setBanner(null);
    applyDocumentState(savedDocRef.current, catalog);
  };

  const handleDuplicate = async () => {
    if (!current || !canWrite || !csrfToken || saving || duplicating) return;
    if (dirty && !(await confirmAction(__("Duplicate the last saved version of this pattern and open the copy? Unsaved local edits will be discarded.")))) {
      return;
    }
    setDuplicating(true);
    setBanner(null);
    try {
      const copy = await patterns.duplicatePattern(current.id, csrfToken);
      dirtyRef.current = false;
      onDirtyChange(false);
      onNavigateHash(`#/patterns/${copy.id}/edit`);
    } catch (cause) {
      const msg = cause instanceof Error ? cause.message : __("Could not duplicate the pattern.");
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, __("Could not duplicate the pattern."));
    } finally { setDuplicating(false); }
  };

  const handleExportCloudZip = async () => {
    if (!current || !canWrite || exporting || saving) return;
    setExporting(true);
    setBanner(null);
    try {
      await downloadPatternCloudZip(current.id, current.slug);
      setBanner({ tone: 'success', text: __("Exported Cloud package “{{slug}}”.", { slug: current.slug }) });
    } catch (cause) {
      const msg = __("Could not export Cloud package “{{slug}}”.", { slug: current.slug });
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, msg);
    } finally { setExporting(false); }
  };

  const handleDelete = async () => {
    if (!current || !canWrite || !csrfToken || saving) return;
    const prompt = dirty
      ? __("Discard unsaved edits and permanently delete pattern “{{value1}}” (#{{value2}})? This cannot be undone.", { value1: current.title, value2: current.id })
      : __("Delete pattern “{{value1}}” (#{{value2}})? This cannot be undone.", { value1: current.title, value2: current.id });
    if (!(await confirmAction(prompt))) return;
    setSaving(true);
    setBanner(null);
    try {
      try {
        await patterns.deletePattern(current.id, current.version, csrfToken);
      } catch (cause) {
        const conflict = parsePatternDeleteConflict(cause);
        if (!conflict) throw cause;
        const rows = conflict.referencing_entries.map(item => `#${item.id} · ${item.type_key} · ${item.title}`).join('\n');
        const warning = __("The pattern is referenced by {{value1}} entries.\n{{value2}}\n\nForce delete? These pages will skip the missing pattern block.", { value1: conflict.referencing_count, value2: rows });
        if (!(await confirmAction(warning))) {
          setBanner({ tone: 'info', text: __("Keep the pattern in use.") });
          return;
        }
        await patterns.deletePattern(current.id, current.version, csrfToken, true);
      }
      dirtyRef.current = false;
      onDirtyChange(false);
      onNavigateHash('#/patterns');
    } catch (cause) {
      const msg = cause instanceof ApiClientError && cause.status === 412
        ? __("The pattern changed (412). Reload before deleting.")
        : (cause instanceof Error ? cause.message : _x("Could not delete the pattern.", "feature.patterns"));
      setBanner({ tone: 'error', text: msg });
      onApiError(cause, _x("Could not delete the pattern.", "feature.patterns"));
    } finally { setSaving(false); }
  };

  const headerTitle = isNew
    ? _x("Create pattern", "feature.patterns")
    : current ? __("Edit pattern: {{title}}", { title: current.title }) : __("Edit pattern");

  return (
    <main className="min-w-0 space-y-5" data-testid="pattern-workspace">
      <AdminPageHeader
        eyebrow={`${__("Appearance")} / ${__("Patterns")}`}
        title={headerTitle}
        description={__("Private patterns share builder layouts. Changes are reflected everywhere they are referenced.")}
        actions={
          <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/patterns')}>
            {__("All patterns")}
          </AdminButton>
        }
      />

      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading patterns…")}</p>}
      {banner && (
        <AdminAlert tone={banner.tone} data-testid="pattern-editor-alert">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span>{banner.text}</span>
            {conflict412 && !isNew && (
              <AdminButton
                variant="secondary"
                size="sm"
                onClick={async () => {
                  if (!dirty || (await confirmAction(__("Discard unsaved edits and reload the latest pattern?")))) {
                    dirtyRef.current = false;
                    forceReloadRef.current = true;
                    setReloadNonce(v => v + 1);
                  }
                }}
              >
                {__("Reload latest")}
              </AdminButton>
            )}
          </div>
        </AdminAlert>
      )}

      <div className="grid grid-cols-1 gap-6 xl:grid-cols-12">
        <div className="min-w-0 space-y-5 xl:col-span-8">
          <section className="space-y-4 rounded-xl border border-zinc-200 bg-white p-5">
            <label className="flex flex-col gap-1.5 text-xs font-medium text-zinc-700">
              <span>{__("Pattern title")} *</span>
              <input
                aria-label={__("Pattern title")}
                className={ADMIN_CONTROL_CLASS}
                maxLength={200}
                value={title}
                required
                disabled={!canWrite || loading}
                onChange={event => {
                  const next = event.target.value;
                  setTitle(next);
                  if (isNew && !slugTouched) setSlug(derivePatternSlug(next));
                }}
              />
            </label>
            <label className="flex flex-col gap-1.5 text-xs font-medium text-zinc-700">
              <span>{__("Private slug")}</span>
              <input
                aria-label={__("Private slug")}
                data-testid="pattern-slug-input"
                className={`${ADMIN_CONTROL_CLASS} font-mono`}
                maxLength={64}
                value={slug}
                required
                disabled={!canWrite || loading}
                onChange={event => { setSlug(event.target.value); setSlugTouched(true); }}
              />
              <span className="text-[11px] font-normal text-zinc-500">
                {__("No public URL; shared via Pattern block.")}
              </span>
            </label>
          </section>

          <PatternContentSection
            isNew={isNew}
            current={current}
            canWrite={canWrite}
            loading={loading}
            activeTab={activeTab}
            onTabChange={setActiveTab}
            themeCatalog={themeCatalog}
            selectedThemeKey={selectedThemeKey}
            loadingStarter={loadingStarter}
            onApplyThemeStarter={key => void applyThemeStarter(key)}
            unfilteredHtmlEnabled={unfilteredHtmlEnabled}
            inlineMode={inlineMode}
            inlineBlockKind={inlineBlockKind}
            onKindChange={handleKindChange}
            inlineText={inlineText}
            onInlineTextChange={handleInlineTextChange}
            blockSummary={blockSummary}
            jsonText={jsonText}
            onJsonChange={handleJsonChange}
            onFormatJson={formatJson}
            parsedDoc={parsedDoc}
            jsonError={jsonError}
            csrfToken={csrfToken}
            onNavigateHash={onNavigateHash}
            onApiError={onApiError}
          />
        </div>

        <PatternEditorSidebar
          isNew={isNew}
          current={current}
          canWrite={canWrite}
          loading={loading}
          saving={saving}
          duplicating={duplicating}
          exporting={exporting}
          dirty={dirty}
          hasJsonError={Boolean(jsonError)}
          onCreate={openInStudio => void createNew(openInStudio)}
          onSave={() => void saveEdit()}
          onDiscard={() => void discardChanges()}
          onDuplicate={() => void handleDuplicate()}
          onExportCloudZip={() => void handleExportCloudZip()}
          onDelete={() => void handleDelete()}
          onNavigateHash={onNavigateHash}
        />
      </div>
    </main>
  );
}
