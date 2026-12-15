import { prepareFields } from '../../fields/usePendingInput.ts';
import { metadataLabel } from '../../i18n/metadata.ts';
import { evaluateConditions } from '../../fields/conditions.ts';
import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import React, { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { ApiClientError } from '../../api/client.ts';
import type { AdminLocaleState } from '../../api/locales.ts';
import {
  getOptionsPageValues,
  putOptionsPageValues,
  type OptionsPageValuesSnapshot,
} from '../../api/optionsPages.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminPageHeader,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { LocaleTabs } from '../../components/LocaleTabs.tsx';
import { isUiOnlyFieldType } from '../../fields/helpers.ts';
import type { FieldSpec } from '../../fields/types.ts';
import { UnifiedFieldForm } from '../../fields/UnifiedFieldForm.tsx';
import { useSiteTimezone } from '../../fields/useSiteTimezone.ts';
import { __ } from '../../i18n/index.tsx';
import type { AuthUser } from '../../types.ts';
export interface CustomOptionsPageViewProps {
  pageKey: string;
  user: AuthUser | null;
  siteInstanceId?: string;
  csrfToken: string | null;
  localeState: AdminLocaleState;
  onApiError: (error: unknown, fallback: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onNavigateHash: (hash: string) => void;
}

interface OptionsPageDraft {
  values: Record<string, unknown>;
  baseline: Record<string, unknown>;
  version: number;
  schemaToken: string;
}

const pageDrafts = new Map<string, OptionsPageDraft>();

function makeScope(
  siteId: string | undefined,
  user: AuthUser | null,
  pageKey: string,
  locale: string,
): string | null {
  if (!siteId || siteId === 'default-site' || !user) return null;
  return JSON.stringify([siteId, user.id, user.role, pageKey, locale]);
}

function sameJson(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

function isMissingRequiredValue(spec: FieldSpec, val: unknown): boolean {
  if (val === undefined || val === null) return true;
  if (typeof val === 'string') return val.trim() === '';
  if (Array.isArray(val)) return val.length === 0;
  if (spec.type === 'secret' && typeof val === 'object') {
    return (val as { clear?: unknown }).clear === true;
  }
  if (spec.type === 'link' && typeof val === 'object') {
    return !String((val as { url?: unknown }).url ?? '').trim();
  }
  return false;
}

function collectMissingRequiredErrors(
  fields: readonly FieldSpec[],
  scopeValues: Record<string, unknown>,
  rootSpecs: readonly FieldSpec[],
  rootValues: Record<string, unknown>,
  isDefaultLocale: boolean,
  readOnlyKeys: ReadonlySet<string>,
  prefix = '',
  out: Record<string, string> = {},
): Record<string, string> {
  let tabVisible = true;
  for (const spec of fields) {
    if (spec.type === 'tab') {
      tabVisible = evaluateConditions(spec.conditions, fields, scopeValues, rootSpecs, rootValues);
      continue;
    }
    if (!tabVisible || isUiOnlyFieldType(spec.type)) continue;
    if (!evaluateConditions(spec.conditions, fields, scopeValues, rootSpecs, rootValues)) continue;

    const fullKey = prefix ? `${prefix}.${spec.key}` : spec.key;
    if (readOnlyKeys.has(fullKey) || readOnlyKeys.has(spec.key)) continue;
    if (!isDefaultLocale && !spec.translatable && prefix === '') continue;

    const val = scopeValues[spec.key];
    const label = metadataLabel(spec, 'label', spec.label);

    if (spec.type === 'group') {
      const childObj = val && typeof val === 'object' && !Array.isArray(val) ? (val as Record<string, unknown>) : {};
      collectMissingRequiredErrors(
        spec.fields ?? [],
        childObj,
        rootSpecs,
        rootValues,
        isDefaultLocale,
        readOnlyKeys,
        fullKey,
        out,
      );
      continue;
    }

    if (spec.type === 'repeater') {
      const rows = Array.isArray(val) ? val : [];
      if (spec.required && rows.length === 0) {
        out[fullKey] = __("{{field}} is required.", { field: label });
      }
      rows.forEach((row, idx) => {
        const rowObj = row && typeof row === 'object' && !Array.isArray(row) ? (row as Record<string, unknown>) : {};
        collectMissingRequiredErrors(
          spec.fields ?? [],
          rowObj,
          rootSpecs,
          rootValues,
          isDefaultLocale,
          readOnlyKeys,
          `${fullKey}[${idx}]`,
          out,
        );
      });
      continue;
    }

    if (spec.required && isMissingRequiredValue(spec, val)) {
      out[fullKey] = __("{{field}} is required.", { field: label });
    }
  }
  return out;
}

function groupContainsError(fields: readonly FieldSpec[], errors: Record<string, string>): boolean {
  const errKeys = Object.keys(errors);
  if (errKeys.length === 0) return false;
  return fields.some(f => {
    if (isUiOnlyFieldType(f.type)) return false;
    return errKeys.some(k => k === f.key || k.startsWith(`${f.key}.`) || k.startsWith(`${f.key}[`));
  });
}

export const CustomOptionsPageView: React.FC<CustomOptionsPageViewProps> = ({
  pageKey,
  user,
  siteInstanceId,
  csrfToken,
  localeState,
  onApiError,
  onDirtyChange,
  onNavigateHash,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const siteTimezone = useSiteTimezone();
  const [selectedLocale, setSelectedLocale] = useState<string>(localeState.defaultLocale?.code ?? '');
  const [snapshot, setSnapshot] = useState<OptionsPageValuesSnapshot | null>(null);
  const [draft, setDraft] = useState<Record<string, unknown>>({});
  const [baseline, setBaseline] = useState<Record<string, unknown>>({});
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [forbidden, setForbidden] = useState(false);
  const [notFound, setNotFound] = useState(false);
  const mountedRef = useRef(true);
  const formRef = useRef<HTMLFormElement>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const activeLocale = selectedLocale || snapshot?.locale || localeState.defaultLocale?.code || 'vi';
  const scope = makeScope(siteInstanceId, user, pageKey, activeLocale);

  const loadValues = useCallback(async (loc: string, signal?: AbortSignal) => {
    if (!user) return;
    setLoading(true);
    setForbidden(false);
    setNotFound(false);
    try {
      const snap = await getOptionsPageValues(pageKey, loc || undefined, signal);
      if (signal?.aborted || !mountedRef.current) return;
      setSnapshot(snap);
      const nextCollapsed: Record<string, boolean> = {};
      for (const grp of snap.groups) {
        if (grp.presentation.collapsed_by_default) {
          nextCollapsed[grp.group_id] = true;
        }
      }
      setCollapsed(nextCollapsed);
      const draftScope = makeScope(siteInstanceId, user, pageKey, snap.locale);
      const remembered = draftScope ? pageDrafts.get(draftScope) : undefined;
      if (remembered && remembered.version === snap.version && remembered.schemaToken === snap.schema_token) {
        setDraft({ ...remembered.values });
        setBaseline({ ...remembered.baseline });
      } else {
        setDraft({ ...snap.values });
        setBaseline({ ...snap.values });
      }
      setFieldErrors({});
      setError('');
    } catch (cause) {
      if (signal?.aborted || !mountedRef.current) return;
      if (cause instanceof ApiClientError && cause.status === 403) {
        setForbidden(true);
      } else if (cause instanceof ApiClientError && cause.status === 404) {
        setNotFound(true);
      } else {
        setError(cause instanceof Error ? cause.message : __("Could not load options page values."));
        onApiError(cause, __("Could not load options page values."));
      }
    } finally {
      if (!signal?.aborted && mountedRef.current) setLoading(false);
    }
  }, [pageKey, siteInstanceId, user, onApiError]);

  useEffect(() => {
    const controller = new AbortController();
    void loadValues(selectedLocale, controller.signal);
    return () => controller.abort();
  }, [loadValues, selectedLocale]);

  const sortedGroups = useMemo(() => {
    if (!snapshot) return [];
    return [...snapshot.groups].sort(
      (a, b) => a.presentation.order - b.presentation.order || a.group_id.localeCompare(b.group_id),
    );
  }, [snapshot]);

  const dirty = useMemo(() => {
    if (!snapshot) return false;
    return sortedGroups.some(grp =>
      grp.fields.some(spec => {
        if (isUiOnlyFieldType(spec.type)) return false;
        if (grp.read_only_keys.includes(spec.key)) return false;
        if (!snapshot.is_default_locale && !spec.translatable) return false;
        return !sameJson(draft[spec.key], baseline[spec.key]);
      }),
    );
  }, [snapshot, sortedGroups, draft, baseline]);

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);
  useEffect(() => () => onDirtyChange?.(false), [onDirtyChange]);

  useEffect(() => {
    if (!scope || !snapshot) return;
    if (dirty) {
      pageDrafts.set(scope, {
        values: { ...draft },
        baseline: { ...baseline },
        version: snapshot.version,
        schemaToken: snapshot.schema_token,
      });
    } else {
      pageDrafts.delete(scope);
    }
  }, [scope, snapshot, dirty, draft, baseline]);

  useAdminSaveShortcut(
    Boolean(snapshot && !loading && !saving && csrfToken && dirty),
    () => formRef.current?.requestSubmit(),
  );

  const handleDiscard = async () => {
    if (!snapshot || saving || !dirty) return;
    if (!(await confirmActionMessage(__("Discard all unsaved changes on this options page?")))) return;
    setDraft({ ...baseline });
    setFieldErrors({});
    setError('');
    setNotice(__("Unsaved changes discarded."));
    if (scope) pageDrafts.delete(scope);
  };

  const handleSave = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!prepareFields()) return;
    if (!snapshot || !csrfToken || saving) return;

    const allRootSpecs = sortedGroups.flatMap(g => g.fields);
    const missingErrors: Record<string, string> = {};
    const expandTargets: Record<string, boolean> = {};
    for (const grp of sortedGroups) {
      const readOnly = new Set<string>(grp.read_only_keys);
      for (const spec of grp.fields) {
        if (!snapshot.is_default_locale && !spec.translatable) readOnly.add(spec.key);
      }
      const grpErrs = collectMissingRequiredErrors(
        grp.fields,
        draft,
        allRootSpecs,
        draft,
        snapshot.is_default_locale,
        readOnly,
      );
      if (Object.keys(grpErrs).length > 0) {
        Object.assign(missingErrors, grpErrs);
        if (grp.presentation.collapsible) {
          expandTargets[grp.group_id] = false;
        }
      }
    }

    if (Object.keys(missingErrors).length > 0) {
      setFieldErrors(missingErrors);
      if (Object.keys(expandTargets).length > 0) {
        setCollapsed(prev => ({ ...prev, ...expandTargets }));
      }
      const firstErrKey = Object.keys(missingErrors)[0];
      setError(missingErrors[firstErrKey]);
      setNotice('');
      if (typeof window !== 'undefined') {
        window.requestAnimationFrame(() => {
          const el = document.querySelector(`[data-field-key="${CSS.escape(firstErrKey)}"]`);
          el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
        });
      }
      return;
    }

    const patch: Record<string, unknown> = {};
    for (const grp of sortedGroups) {
      const readOnly = new Set(grp.read_only_keys);
      for (const spec of grp.fields) {
        if (isUiOnlyFieldType(spec.type) || readOnly.has(spec.key)) continue;
        if (!snapshot.is_default_locale && !spec.translatable) continue;
        if (spec.type === 'secret') {
          if (typeof draft[spec.key] === 'string' && (draft[spec.key] as string).length > 0) {
            patch[spec.key] = draft[spec.key];
          } else if (
            draft[spec.key] &&
            typeof draft[spec.key] === 'object' &&
            (draft[spec.key] as { clear?: unknown }).clear === true
          ) {
            patch[spec.key] = { clear: true };
          }
          continue;
        }
        if (!sameJson(draft[spec.key], baseline[spec.key])) {
          patch[spec.key] = draft[spec.key] ?? null;
        }
      }
    }

    if (Object.keys(patch).length === 0) {
      setFieldErrors({});
      setNotice(__("No changes to save."));
      return;
    }

    setSaving(true);
    setFieldErrors({});
    setError('');
    setNotice('');
    try {
      const saved = await putOptionsPageValues(
        pageKey,
        snapshot.version,
        { values: patch, expected_schema_token: snapshot.schema_token },
        csrfToken,
        snapshot.locale,
      );
      if (!mountedRef.current) return;
      setSnapshot(saved);
      setDraft({ ...saved.values });
      setBaseline({ ...saved.values });
      if (scope) pageDrafts.delete(scope);
      setNotice(__("Saved options for {{value1}}.", { value1: saved.locale }));
    } catch (cause) {
      if (!mountedRef.current) return;
      const msg = cause instanceof ApiClientError && (cause.status === 412 || cause.status === 409)
        ? __("Options changed concurrently (412/409). Your edits are kept; reload before saving.")
        : cause instanceof Error
          ? cause.message
          : __("Could not save options page values.");
      setError(msg);
      onApiError(cause, __("Could not save options page values."));
    } finally {
      if (mountedRef.current) setSaving(false);
    }
  };

  if (!user) return null;
  if (forbidden) {
    return (
      <AdminAlert tone="error" data-testid="options-page-forbidden">
        {__("You do not have permission to edit this options page.")}
      </AdminAlert>
    );
  }
  if (notFound) {
    return (
      <section className="space-y-3" data-testid="options-page-not-found">
        <AdminAlert tone="warning">{__("Options page {{value1}} was not found.", { value1: pageKey })}</AdminAlert>
        {user.role === 'admin' && (
          <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/content-structure/options-pages')}>
            {__("Back to options pages")}
          </AdminButton>
        )}
      </section>
    );
  }

  return (
    <section className="w-full min-w-0 space-y-5" data-testid="custom-options-page-view" data-page-key={pageKey}>
      <AdminPageHeader
        eyebrow={<>{__("Options Page")} · <span className="font-mono">custom:{pageKey}</span></>}
        title={snapshot?.page?.title ?? pageKey}
        description={snapshot?.page?.description ? metadataLabel(snapshot.page, 'description', snapshot.page.description) : undefined}
        actions={<>
          {snapshot && <AdminBadge tone="neutral">v{snapshot.version}</AdminBadge>}
          {user.role === 'admin' && snapshot?.page?.parent_menu === 'appearance' &&
            snapshot.page.provider_status === 'active' && snapshot.page.declaration_state === 'declared' && (
            <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash(`#/studio/options/custom/${encodeURIComponent(pageKey)}`)}>
              {__("Open in Studio")}
            </AdminButton>
          )}
          {user.role === 'admin' && (
            <AdminButton variant="secondary" size="sm" onClick={() => onNavigateHash('#/content-structure/options-pages')}>
              {__("Manage options pages")}
            </AdminButton>
          )}
        </>}
      />

      <LocaleTabs
        localeState={localeState}
        activeLocale={activeLocale}
        onSelectLocale={async nextLoc => {
          if (nextLoc === activeLocale) return;
          if (dirty && !(await confirmActionMessage(__("Switch language and discard unsaved changes in this tab?")))) return;
          setSelectedLocale(nextLoc);
        }}
        testId="options-page-locale-tabs"
      />

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {loading && <p role="status" className="text-xs text-zinc-500">{__("Loading options…")}</p>}

      {snapshot && !loading && (
        <form ref={formRef} onSubmit={e => void handleSave(e)} className="space-y-4">
          {sortedGroups.length === 0 ? (
            <AdminAlert tone="info" className="flex flex-wrap items-center justify-between gap-3">
              <span>{__("No active field groups are attached to options_page = custom:{{value1}} yet.", { value1: pageKey })}</span>
              {user.role === 'admin' && (
                <AdminButton type="button" variant="secondary" size="sm" onClick={() => onNavigateHash('#/content-structure/field-groups')}>
                  {__("Manage field groups")}
                </AdminButton>
              )}
            </AdminAlert>
          ) : (
            sortedGroups.map(grp => {
              const isCollapsed = grp.presentation.collapsible && Boolean(collapsed[grp.group_id]);
              const readOnly = new Set<string>(grp.read_only_keys);
              for (const spec of grp.fields) {
                if (!snapshot.is_default_locale && !spec.translatable) readOnly.add(spec.key);
              }
              const hasErr = groupContainsError(grp.fields, fieldErrors);
              const content = <>
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <h3 className="text-sm font-semibold text-zinc-950">{metadataLabel(grp, 'title', grp.title)}</h3>
                    {grp.description && <p className="text-xs text-zinc-500">{metadataLabel(grp, 'description', grp.description)}</p>}
                  </div>
                  {grp.presentation.collapsible && (
                    <AdminButton type="button" variant="secondary" size="sm" aria-expanded={!isCollapsed}
                      onClick={() => setCollapsed(prev => ({ ...prev, [grp.group_id]: !prev[grp.group_id] }))}>
                      {isCollapsed ? __("Expand") : __("Collapse")}
                    </AdminButton>
                  )}
                </div>

                {!isCollapsed && <>
                  {Object.keys(snapshot.fallback_locales).some(fk => grp.fields.some(f => f.key === fk)) && (
                    <div className="flex flex-wrap gap-2">
                      {grp.fields.filter((spec: FieldSpec) => Boolean(snapshot.fallback_locales[spec.key])).map(spec => (
                        <AdminBadge key={spec.key} tone="warning">
                          {metadataLabel(spec, 'label', spec.label)}: {__("Fallback ({{value1}})", { value1: snapshot.fallback_locales[spec.key] })}
                        </AdminBadge>
                      ))}
                    </div>
                  )}
                  <UnifiedFieldForm
                    fields={grp.fields} context="options" layoutMode="grid" labelPlacement={grp.presentation.label_placement}
                    values={draft} savedValues={baseline} readOnlyKeys={readOnly} fieldErrors={fieldErrors}
                    csrfToken={csrfToken} locale={snapshot.locale} siteTimezone={siteTimezone} disabled={saving}
                    onChange={next => {
                      setDraft(prev => ({ ...prev, ...next }));
                      setFieldErrors(prevErrs => {
                        if (Object.keys(prevErrs).length === 0) return prevErrs;
                        const nextErrs = { ...prevErrs };
                        for (const k of Object.keys(next)) {
                          for (const errKey of Object.keys(nextErrs)) {
                            if (errKey === k || errKey.startsWith(`${k}.`) || errKey.startsWith(`${k}[`)) delete nextErrs[errKey];
                          }
                        }
                        return nextErrs;
                      });
                    }}
                    onApiError={onApiError}
                  />
                </>}
              </>;

              return grp.presentation.style === 'seamless' ? (
                <div key={grp.group_id} className="space-y-3 py-2" data-options-group={grp.group_id}>{content}</div>
              ) : (
                <AdminSubPanel as="section" key={grp.group_id} className={`space-y-3 ${hasErr ? 'border-l-2 border-rose-400 pl-3' : ''}`.trim()} data-options-group={grp.group_id}>
                  {content}
                </AdminSubPanel>
              );
            })
          )}

          {sortedGroups.length > 0 && (
            <div className="flex flex-wrap items-center gap-3">
              <AdminButton type="submit" variant="primary" loading={saving} disabled={!csrfToken || !dirty}>
                {saving ? __("Saving…") : __("Save options")}
              </AdminButton>
              <AdminButton type="button" variant="secondary" disabled={saving || !dirty} onClick={() => void handleDiscard()}>
                {__("Discard changes")}
              </AdminButton>
              <span className="text-xs text-zinc-500">{dirty ? __("Unsaved changes") : __("All changes saved")}</span>
            </div>
          )}
        </form>
      )}
    </section>
  );
};
