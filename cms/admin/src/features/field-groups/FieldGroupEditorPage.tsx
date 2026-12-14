import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useAdminSaveShortcut } from '../../components/useAdminSaveShortcut.ts';
import { useRowUids } from '../../components/useRowUids.ts';
import React, { useEffect, useMemo, useRef, useState } from 'react';
import { ApiClientError } from '../../api/client.ts';
import { createFieldGroup, updateFieldGroup } from '../../api/content.ts';
import {
  ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS, AdminAlert, AdminBadge,
  AdminButton, AdminPageHeader, AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import type { FieldSpec } from '../../fields/types.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import type { FieldGroupPresentation, FieldGroupRecord, LocationRuleGroups, UserFieldGroupInput } from '../content/types.ts';
import {
  countDataFields, createBlankFieldSpec, DEFAULT_PRESENTATION, hasAnyPublicFieldRecursive,
  inferDomainFromLocation, isLocationRestrictedToAdminOnly, locationHasEntryTaxonomy,
  moveArrayItem, snakeKeyFromLabel, syncFieldsForDomain, uniqueFieldKey,
} from './fieldBuilderHelpers.ts';
import { parseFieldGroupPrefillFromHash, type FieldGroupLocationPrefill } from './fieldGroupPrefill.ts';
import { validateFieldGroupForm, type FieldValidationIssue } from './fieldGroupValidation.ts';
import { FieldGroupPresentationPanel } from './FieldPresentationTab.tsx';
import { FieldSpecEditorCard } from './FieldSpecEditorCard.tsx';
import { loadFieldTargetCatalog, LocationRulesBuilder, type FieldTargetCatalog } from './LocationRulesBuilder.tsx';

interface FieldGroupEditorPageProps {
  existing: FieldGroupRecord | null;
  duplicateSource?: FieldGroupRecord | null;
  prefill?: FieldGroupLocationPrefill | null;
  csrfToken: string | null;
  onSaved: (saved: FieldGroupRecord) => void;
  onCancel: () => void;
  onApiError: (error: unknown, fallback: string) => void;
  onDirtyChange: (dirty: boolean) => void;
}

function initialLocationFor(seed: FieldGroupRecord | null, prefill: FieldGroupLocationPrefill | null): LocationRuleGroups {
  if (seed?.location) return structuredClone(seed.location);
  const resolved = prefill ?? (typeof window !== 'undefined' ? parseFieldGroupPrefillFromHash(window.location.hash) : null);
  return resolved ? [[{ param: resolved.param, op: 'eq', value: resolved.value }]] : [[{ param: 'content_type', op: 'eq', value: 'post' }]];
}

export const FieldGroupEditorPage: React.FC<FieldGroupEditorPageProps> = ({
  existing, duplicateSource, prefill = null, csrfToken, onSaved, onCancel, onApiError, onDirtyChange,
}) => {
  useI18n();
  const confirmActionMessage = useAdminConfirm();
  const seed = existing ?? duplicateSource ?? null;
  const isEdit = Boolean(existing);
  const isReadOnlyProvider = Boolean(existing && existing.owner.kind !== 'user');
  const formRef = useRef<HTMLFormElement>(null);

  const initialLocation = useMemo(
    () => initialLocationFor(seed, prefill),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [seed?.group_id, seed?.version, duplicateSource?.group_id, prefill?.param, prefill?.value],
  );
  const initialTitle = duplicateSource ? `${duplicateSource.title} (Copy)` : (seed?.title ?? '');
  const initialLocalKey = duplicateSource ? `${duplicateSource.local_key}_copy`.slice(0, 64) : (seed?.local_key ?? '');
  const initialDescription = seed?.description ?? '';
  const initialActive = seed?.active ?? true;
  const initialPresentation = useMemo(
    () => structuredClone(seed?.presentation ?? DEFAULT_PRESENTATION),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [seed?.group_id, seed?.version, duplicateSource?.group_id],
  );
  const initialFields = useMemo<FieldSpec[]>(
    () => structuredClone(seed?.fields ?? [createBlankFieldSpec([], false)]),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [seed?.group_id, seed?.version, duplicateSource?.group_id],
  );

  const [title, setTitle] = useState(initialTitle);
  const [localKey, setLocalKey] = useState(initialLocalKey);
  const [keyManuallyEdited, setKeyManuallyEdited] = useState(Boolean(seed));
  const [description, setDescription] = useState(initialDescription);
  const [active, setActive] = useState(initialActive);
  const [location, setLocation] = useState<LocationRuleGroups>(() => structuredClone(initialLocation));
  const [presentation, setPresentation] = useState<FieldGroupPresentation>(() => structuredClone(initialPresentation));
  const [orderInput, setOrderInput] = useState(() => String(initialPresentation.order));
  const [fields, setFields] = useState<FieldSpec[]>(() => structuredClone(initialFields));
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [liveStatus, setLiveStatus] = useState('');
  const [validationErrors, setValidationErrors] = useState<Record<string, FieldValidationIssue>>({});
  const [forceRevealSeq, setForceRevealSeq] = useState(0);
  const [expandCmd, setExpandCmd] = useState<{ seq: number; open: boolean }>({ seq: 0, open: false });

  const [catalog, setCatalog] = useState<FieldTargetCatalog>({
    contentTypes: [], taxonomies: [], layouts: null, themeIds: [], optionsPages: [], loadError: '',
  });
  const [catalogRetry, setCatalogRetry] = useState(0);

  useEffect(() => {
    let alive = true;
    void loadFieldTargetCatalog(onApiError).then(loaded => { if (alive) setCatalog(loaded); });
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [catalogRetry]);

  const initialSerialized = useMemo(() => JSON.stringify({
    title: initialTitle, localKey: initialLocalKey, description: initialDescription,
    active: initialActive, location: initialLocation, presentation: initialPresentation, fields: initialFields,
  }), [initialTitle, initialLocalKey, initialDescription, initialActive, initialLocation, initialPresentation, initialFields]);

  const rowUids = useRowUids(fields);
  const [expandedByUid, setExpandedByUid] = useState<Record<string, boolean>>({});
  const knownUidsRef = useRef<Set<string>>(new Set());
  const mountedRef = useRef(false);

  useEffect(() => {
    if (!mountedRef.current) {
      mountedRef.current = true;
      knownUidsRef.current = new Set(rowUids);
      setExpandedByUid(rowUids[0] ? { [rowUids[0]]: true } : {});
      return;
    }
    const added = rowUids.filter(uid => !knownUidsRef.current.has(uid));
    knownUidsRef.current = new Set(rowUids);
    if (added.length === 0) return;
    setExpandedByUid(prev => ({ ...prev, ...Object.fromEntries(added.map(uid => [uid, true])) }));
    if (typeof window !== 'undefined') {
      const target = added[added.length - 1];
      window.requestAnimationFrame(() => {
        document.querySelector<HTMLInputElement>(`[data-field-card-uid="${CSS.escape(target)}"] input[data-field-label-input]`)?.focus();
      });
    }
  }, [rowUids]);

  const dirty = !isReadOnlyProvider &&
    JSON.stringify({ title, localKey, description, active, location, presentation, fields }) !== initialSerialized;

  useEffect(() => {
    onDirtyChange(dirty);
    return () => onDirtyChange(false);
  }, [dirty, onDirtyChange]);

  useAdminSaveShortcut(!isReadOnlyProvider && !saving && Boolean(csrfToken), () => formRef.current?.requestSubmit());

  const domain = inferDomainFromLocation(location);
  const adminOnlyLoc = isLocationRestrictedToAdminOnly(location);
  const hasAdminPublicConflict = adminOnlyLoc && hasAnyPublicFieldRecursive(fields);
  const hasSyncCycleConflict = domain === 'content' && locationHasEntryTaxonomy(location) &&
    fields.some(f => f.type === 'term_ref' && f.sync_entry_terms);
  const dataFieldCount = countDataFields(fields);

  const handleAddField = () => {
    const next = createBlankFieldSpec(fields, adminOnlyLoc, 'text', domain);
    setFields(prev => [...prev, next]);
    setLiveStatus(__("Added field {{value1}}.", { value1: next.key }));
  };

  const handleExpandAll = (open: boolean) => {
    setExpandedByUid(Object.fromEntries(rowUids.map(uid => [uid, open])));
    setExpandCmd(prev => ({ seq: prev.seq + 1, open }));
  };

  const jumpToCard = (idx: number) => {
    const uid = rowUids[idx];
    if (!uid) return;
    setExpandedByUid(prev => ({ ...prev, [uid]: true }));
    if (typeof window !== 'undefined') {
      window.requestAnimationFrame(() => {
        document.querySelector(`[data-field-card-uid="${CSS.escape(uid)}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
      });
    }
  };

  const handleDiscard = async () => {
    if (!dirty || saving) return;
    if (!(await confirmActionMessage(__("Discard all unsaved changes to this field group?")))) return;
    setTitle(initialTitle);
    setLocalKey(initialLocalKey);
    setKeyManuallyEdited(Boolean(seed));
    setDescription(initialDescription);
    setActive(initialActive);
    setLocation(structuredClone(initialLocation));
    setPresentation(structuredClone(initialPresentation));
    setOrderInput(String(initialPresentation.order));
    setFields(structuredClone(initialFields));
    setValidationErrors({});
    setError('');
    setNotice(__("Unsaved changes discarded."));
  };

  const handleLocationChange = (nextLocation: LocationRuleGroups) => {
    setLocation(nextLocation);
    const nextDomain = inferDomainFromLocation(nextLocation);
    const nextAdminOnly = isLocationRestrictedToAdminOnly(nextLocation);
    if (nextDomain !== domain) setFields(prev => syncFieldsForDomain(prev, nextDomain, nextAdminOnly));
  };

  const revealValidationMap = (issues: Record<string, FieldValidationIssue>, firstPath: string | null) => {
    setValidationErrors(issues);
    setForceRevealSeq(seq => seq + 1);
    const rootIndexes = new Set(Object.keys(issues).map(p => Number(p.split('.')[0])).filter(Number.isInteger));
    if (rootIndexes.size > 0) {
      setExpandedByUid(prev => {
        const next = { ...prev };
        for (const rIdx of rootIndexes) { if (rowUids[rIdx]) next[rowUids[rIdx]] = true; }
        return next;
      });
    }
    if (firstPath && typeof window !== 'undefined') {
      const targetUid = rowUids[Number(firstPath.split('.')[0])];
      window.requestAnimationFrame(() => {
        window.requestAnimationFrame(() => {
          const targetEl = document.querySelector(`[data-field-path="${CSS.escape(firstPath)}"]`)
            ?? (targetUid ? document.querySelector(`[data-field-card-uid="${CSS.escape(targetUid)}"]`) : null);
          targetEl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
        });
      });
    }
  };

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!csrfToken || saving || isReadOnlyProvider) return;
    setError('');
    setNotice('');

    const check = validateFieldGroupForm({ title, localKey, fields, domain, adminOnlyLocation: adminOnlyLoc, location });
    if (check.formError) {
      setError(check.formError);
      revealValidationMap(check.fieldErrors, check.firstPath);
      return;
    }
    setValidationErrors({});

    const input: UserFieldGroupInput = {
      local_key: localKey.trim(), title: title.trim(), description: description.trim(),
      location, presentation, active, fields: syncFieldsForDomain(fields, domain, adminOnlyLoc),
    };

    setSaving(true);
    try {
      const saved = isEdit && existing
        ? await updateFieldGroup(existing.group_id, existing.version, input, csrfToken)
        : await createFieldGroup(input, csrfToken);
      onDirtyChange(false);
      onSaved(saved);
    } catch (cause) {
      if (cause instanceof ApiClientError && (cause.status === 409 || cause.status === 412 || cause.status === 422 || cause.status === 400)) {
        setError(cause.message);
        const matchIdx = fields.findIndex(f => f.key && cause.message.includes(f.key));
        if (matchIdx >= 0) {
          revealValidationMap({ [String(matchIdx)]: { path: String(matchIdx), message: cause.message, tab: 'general' } }, String(matchIdx));
        }
      } else {
        onApiError(cause, __("Could not save field group."));
        setError(cause instanceof Error ? cause.message : __("Could not save field group."));
      }
    } finally {
      setSaving(false);
    }
  };

  return (
    <form ref={formRef} onSubmit={handleSubmit} className="space-y-5" data-testid="field-group-editor">
      <AdminPageHeader
        eyebrow={__("Content Models / Field groups")}
        title={isReadOnlyProvider ? existing?.title : isEdit ? __("Edit field group") : __("Create field group")}
        description={isReadOnlyProvider
          ? __("This field group is owned by a theme or plugin and is read-only here.")
          : __("Configure fields, location display targets, presentation style and conditional rules.")}
        actions={<>
          {existing && <AdminBadge tone="neutral">{existing.group_id} · v{existing.version}</AdminBadge>}
          {existing && existing.status !== 'active' && <AdminBadge tone="warning">{__("Withdrawn")}</AdminBadge>}
          <AdminBadge tone={active ? 'success' : 'neutral'}>{active ? __("Active") : __("Inactive")}</AdminBadge>
          <AdminButton type="button" variant="secondary" size="md" onClick={onCancel}>{__("Back to list")}</AdminButton>
          {!isReadOnlyProvider && (
            <AdminButton type="submit" variant="primary" size="md" loading={saving} disabled={!csrfToken} data-testid="save-field-group-top-btn">
              {saving ? __("Saving…") : isEdit ? __("Save field group") : __("Create field group")}
            </AdminButton>
          )}
        </>}
      />

      {error && <AdminAlert tone="error">{error}</AdminAlert>}
      {notice && <AdminAlert tone="success">{notice}</AdminAlert>}
      {hasAdminPublicConflict && (
        <AdminAlert tone="warning">{__("Location rules restrict this group to Admin only. Change public fields to Private in Presentation & Access.")}</AdminAlert>
      )}
      {hasSyncCycleConflict && (
        <AdminAlert tone="warning">{__("A term_ref field with sync_entry_terms enabled cannot be combined with an entry_taxonomy location rule.")}</AdminAlert>
      )}

      <AdminSubPanel divider={false} className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-800">
          <span>{__("Group title *")}</span>
          <input type="text" className={ADMIN_CONTROL_CLASS} value={title} disabled={isReadOnlyProvider || saving} maxLength={100} required
            onChange={e => {
              const nextTitle = e.target.value;
              setTitle(nextTitle);
              if (!isEdit && !keyManuallyEdited && nextTitle.trim()) setLocalKey(snakeKeyFromLabel(nextTitle));
            }} />
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-800">
          <span>{__("Local key *")}</span>
          <input type="text" className={`${ADMIN_CONTROL_CLASS} font-mono`} value={localKey} disabled={isReadOnlyProvider || isEdit || saving} maxLength={64} required
            onChange={e => { setKeyManuallyEdited(true); setLocalKey(e.target.value); }} />
        </label>
        <label className="flex items-center gap-2 self-end pb-2 text-sm text-zinc-800">
          <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={active} disabled={isReadOnlyProvider || saving}
            onChange={e => setActive(e.target.checked)} />
          <span>{__("Active group")}</span>
        </label>
        <label className="flex flex-col gap-1 text-xs font-medium text-zinc-800 sm:col-span-3">
          <span>{__("Description")}</span>
          <input type="text" className={ADMIN_CONTROL_CLASS} value={description} disabled={isReadOnlyProvider || saving} maxLength={500}
            onChange={e => setDescription(e.target.value)} />
        </label>
      </AdminSubPanel>

      <AdminSubPanel as="section" className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-zinc-950">{__("Fields")} ({dataFieldCount}/64)</h3>
            <p className="text-xs text-zinc-500">{__("Drag cards or use ↑/↓ buttons to set editor display order.")}</p>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {fields.length > 0 && <>
              <AdminButton type="button" variant="secondary" size="sm" onClick={() => handleExpandAll(true)}>{__("Expand all")}</AdminButton>
              <AdminButton type="button" variant="secondary" size="sm" onClick={() => handleExpandAll(false)}>{__("Collapse all")}</AdminButton>
            </>}
            {!isReadOnlyProvider && (
              <AdminButton type="button" variant="secondary" size="sm" disabled={saving || dataFieldCount >= 64} data-testid="add-field-btn" onClick={handleAddField}>
                {__("+ Add field")}
              </AdminButton>
            )}
          </div>
        </div>

        {fields.length >= 1 && (
          <div className="flex flex-wrap items-center gap-1.5" aria-label={__("Field jump outline")} data-testid="field-jump-outline">
            {fields.map((spec, idx) => {
              const pathStr = String(idx);
              const hasErr = Object.keys(validationErrors).some(k => k === pathStr || k.startsWith(`${pathStr}.`));
              return (
                <AdminButton key={rowUids[idx]} type="button" size="sm" variant="secondary" onClick={() => jumpToCard(idx)}
                  className={hasErr ? 'border-rose-300 bg-rose-50 text-rose-700 hover:border-rose-400 hover:bg-rose-100' : undefined}>
                  #{idx + 1} · {spec.label || spec.key || __("Untitled field")}
                </AdminButton>
              );
            })}
          </div>
        )}

        <span className="sr-only" aria-live="polite">{liveStatus}</span>
        <div className="space-y-2.5">
          {fields.map((spec, idx) => {
            const uid = rowUids[idx];
            const isOpen = expandedByUid[uid] ?? (!mountedRef.current ? idx === 0 : true);
            return (
              <FieldSpecEditorCard
                key={uid} cardUid={uid} fieldPath={String(idx)} field={spec} index={idx} total={fields.length}
                siblings={fields} rootFields={fields} domain={domain} location={location} adminOnlyLocation={adminOnlyLoc}
                disabled={isReadOnlyProvider || saving} expanded={isOpen}
                onToggleExpanded={() => setExpandedByUid(prev => ({ ...prev, [uid]: !isOpen }))}
                expandCommand={expandCmd} validationErrors={validationErrors} forceRevealSeq={forceRevealSeq}
                contentTypes={catalog.contentTypes} taxonomies={catalog.taxonomies}
                onChange={next => setFields(prev => prev.map((item, i) => (i === idx ? next : item)))}
                onMove={delta => {
                  setFields(prev => moveArrayItem(prev, idx, idx + delta));
                  setLiveStatus(__("Reordered field {{value1}}.", { value1: spec.key }));
                }}
                onDuplicate={() => {
                  const clone = structuredClone(spec);
                  clone.key = uniqueFieldKey(`${spec.key}_copy`, fields);
                  clone.label = `${spec.label} (Copy)`;
                  setFields(prev => [...prev.slice(0, idx + 1), clone, ...prev.slice(idx + 1)]);
                  setLiveStatus(__("Duplicated field {{value1}}.", { value1: spec.key }));
                }}
                onRemove={() => setFields(prev => prev.filter((_, i) => i !== idx))}
                onDragStart={isReadOnlyProvider ? undefined : () => setDragIdx(idx)}
                onDragOver={isReadOnlyProvider ? undefined : e => { if (dragIdx !== null) e.preventDefault(); }}
                onDrop={isReadOnlyProvider ? undefined : e => {
                  e.preventDefault();
                  if (dragIdx !== null && dragIdx !== idx) {
                    setFields(prev => moveArrayItem(prev, dragIdx, idx));
                    setLiveStatus(__("Moved field to position {{value1}}.", { value1: idx + 1 }));
                  }
                  setDragIdx(null);
                }}
              />
            );
          })}
        </div>
      </AdminSubPanel>

      <LocationRulesBuilder location={location} disabled={isReadOnlyProvider || saving} catalog={catalog}
        onRetryCatalog={() => setCatalogRetry(n => n + 1)} onChange={handleLocationChange} onApiError={onApiError} />

      <FieldGroupPresentationPanel presentation={presentation} orderInput={orderInput} disabled={isReadOnlyProvider || saving}
        onChangePresentation={setPresentation} onChangeOrderInput={setOrderInput} />

      {!isReadOnlyProvider && (
        <div className="sticky bottom-3 z-10 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-zinc-50/95 px-4 py-3 backdrop-blur-xs" data-testid="field-group-sticky-bar">
          <div className="flex flex-wrap items-center gap-2 text-xs text-zinc-600">
            <AdminBadge tone={dirty ? 'warning' : 'neutral'}>{dirty ? __("Unsaved changes") : __("All changes saved")}</AdminBadge>
            <span>{__("{{count}}/64 fields", { count: dataFieldCount })}</span>
            <span className="hidden text-zinc-400 sm:inline">· Ctrl/Cmd+S</span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <AdminButton type="button" variant="secondary" size="md" disabled={saving || !dirty} onClick={() => void handleDiscard()}>
              {__("Discard changes")}
            </AdminButton>
            <AdminButton type="submit" variant="primary" size="md" loading={saving} disabled={!csrfToken} data-testid="save-field-group-btn">
              {saving ? __("Saving…") : isEdit ? __("Save field group") : __("Create field group")}
            </AdminButton>
          </div>
        </div>
      )}
    </form>
  );
};
