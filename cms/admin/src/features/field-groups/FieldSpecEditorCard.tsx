import React, { useEffect, useRef, useState } from 'react';
import type { OwnedContentTypeWithSettings } from '../../api/content.ts';
import type { TaxonomyDefinition } from '../../api/taxonomy.ts';
import {
  ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS, AdminAlert, AdminButton, AdminTabs, type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { useRowUids } from '../../components/useRowUids.ts';
import type { FieldAcl, FieldSpec, FieldType, MessageTone, RichTextToolbar, SelectOptionsSource } from '../../fields/types.ts';
import { N__, __, useI18n } from '../../i18n/index.tsx';
import type { FieldGroupDomain, LocationRuleGroups } from '../content/types.ts';
import { FieldAdvancedSettings } from './FieldAdvancedSettings.tsx';
import { FieldChoicesEditor } from './FieldChoicesEditor.tsx';
import { FieldConditionalLogicEditor } from './FieldConditionalLogicEditor.tsx';
import { FieldPresentationTab } from './FieldPresentationTab.tsx';
import { FieldRelationalSettings } from './FieldRelationalSettings.tsx';
import {
  createBlankFieldSpec, DATA_FIELD_TYPES, locationHasEntryTaxonomy, moveArrayItem, snakeKeyFromLabel, uniqueFieldKey,
} from './fieldBuilderHelpers.ts';
import type { FieldEditorTab, FieldValidationIssue } from './fieldGroupValidation.ts';

const OPTIONS_SOURCE_LABELS: Record<SelectOptionsSource, string> = {
  menus: N__('Navigation menus'), menu_slots: N__('Theme menu slots'), contact_forms: N__('Contact forms'),
  content_types: N__('Content types'), taxonomies: N__('Taxonomies'), context_fields: N__('Context fields'),
  template_parts: N__('Template parts'), patterns: N__('Patterns'),
};

const FIELD_TYPE_GROUPS = (() => {
  const map = new Map<string, Array<{ type: FieldType; label: string }>>();
  for (const ft of DATA_FIELD_TYPES) {
    const list = map.get(ft.group) ?? [];
    list.push({ type: ft.type, label: ft.label });
    map.set(ft.group, list);
  }
  return Array.from(map.entries());
})();

interface FieldSpecEditorCardProps {
  field: FieldSpec;
  index: number;
  total: number;
  siblings: readonly FieldSpec[];
  rootFields: readonly FieldSpec[];
  domain: FieldGroupDomain;
  location: LocationRuleGroups;
  adminOnlyLocation: boolean;
  depth?: number;
  disabled?: boolean;
  cardUid?: string;
  fieldPath?: string;
  expanded?: boolean;
  onToggleExpanded?: () => void;
  expandCommand?: { seq: number; open: boolean };
  validationErrors?: Record<string, FieldValidationIssue>;
  forceRevealSeq?: number;
  contentTypes?: readonly OwnedContentTypeWithSettings[];
  taxonomies?: readonly TaxonomyDefinition[];
  onChange: (next: FieldSpec) => void;
  onMove: (delta: -1 | 1) => void;
  onDuplicate: () => void;
  onRemove: () => void;
  onDragStart?: () => void;
  onDragOver?: (e: React.DragEvent) => void;
  onDrop?: (e: React.DragEvent) => void;
}

export const FieldSpecEditorCard: React.FC<FieldSpecEditorCardProps> = ({
  field, index, total, siblings, rootFields, domain, location, adminOnlyLocation,
  depth = 0, disabled = false, cardUid, fieldPath, expanded: controlledExpanded,
  onToggleExpanded, expandCommand, validationErrors, forceRevealSeq = 0,
  contentTypes = [], taxonomies = [], onChange, onMove, onDuplicate, onRemove, onDragStart, onDragOver, onDrop,
}) => {
  useI18n();
  const [localExpanded, setLocalExpanded] = useState(index === 0 && depth === 0);
  const expanded = controlledExpanded ?? localExpanded;
  const toggleExpanded = onToggleExpanded ?? (() => setLocalExpanded(v => !v));

  const [tab, setTab] = useState<FieldEditorTab>('general');
  const [keyManuallyEdited, setKeyManuallyEdited] = useState(Boolean(field.key && !/^new_field(?:_\d+)?$/.test(field.key)));
  const [liveStatus, setLiveStatus] = useState('');

  const myPath = fieldPath ?? String(index);
  const myIssue = validationErrors?.[myPath];
  const hasChildIssue = Boolean(
    validationErrors && Object.keys(validationErrors).some(k => k.startsWith(`${myPath}.`)),
  );
  const hasDescendantIssue = Boolean(myIssue || hasChildIssue);

  const subfields = field.fields ?? [];
  const subRowUids = useRowUids(subfields);
  const [subExpandedByUid, setSubExpandedByUid] = useState<Record<string, boolean>>({});
  const knownSubUidsRef = useRef<Set<string>>(new Set());
  const subMountedRef = useRef(false);

  const lastExpandSeqRef = useRef(expandCommand?.seq ?? 0);
  useEffect(() => {
    if (!expandCommand || expandCommand.seq === lastExpandSeqRef.current) return;
    lastExpandSeqRef.current = expandCommand.seq;
    if (controlledExpanded === undefined) setLocalExpanded(expandCommand.open);
  }, [expandCommand, controlledExpanded]);

  const lastRevealSeqRef = useRef(0);
  useEffect(() => {
    if (forceRevealSeq !== lastRevealSeqRef.current) {
      lastRevealSeqRef.current = forceRevealSeq;
      if (hasDescendantIssue) {
        if (controlledExpanded === undefined) setLocalExpanded(true);
        setTab(myIssue ? myIssue.tab : 'general');
        if (hasChildIssue && subfields.length > 0 && validationErrors) {
          const failingSubUids = subRowUids.filter((_, subIdx) => {
            const subPath = `${myPath}.${subIdx}`;
            return Object.keys(validationErrors).some(k => k === subPath || k.startsWith(`${subPath}.`));
          });
          if (failingSubUids.length > 0) {
            setSubExpandedByUid(prev => ({
              ...prev,
              ...Object.fromEntries(failingSubUids.map(uid => [uid, true])),
            }));
          }
        }
      }
    } else if (myIssue && hasDescendantIssue) {
      if (controlledExpanded === undefined) setLocalExpanded(true);
      setTab(myIssue.tab);
    }
  }, [forceRevealSeq, hasDescendantIssue, hasChildIssue, myIssue, controlledExpanded, myPath, subfields.length, subRowUids, validationErrors]);

  const isUiOnly = field.type === 'tab' || field.type === 'accordion' || field.type === 'message';
  const hasOptions = field.type === 'select' || field.type === 'checkbox' || field.type === 'radio_buttons';
  const isContainer = field.type === 'group' || field.type === 'repeater';
  const canSyncEntryTerms = domain === 'content' && depth === 0 && field.type === 'term_ref' && !locationHasEntryTaxonomy(location);

  const update = (patch: Partial<FieldSpec>) => onChange({ ...field, ...patch });
  const updateAcl = (patch: Partial<FieldAcl>) =>
    update({ acl: { min_view_role: 'editor', min_edit_role: 'editor', public_exposure: 'public', ...field.acl, ...patch } });

  useEffect(() => {
    if (!subMountedRef.current) {
      subMountedRef.current = true;
      knownSubUidsRef.current = new Set(subRowUids);
      return;
    }
    const added = subRowUids.filter(uid => !knownSubUidsRef.current.has(uid));
    knownSubUidsRef.current = new Set(subRowUids);
    if (added.length === 0) return;
    setSubExpandedByUid(prev => ({ ...prev, ...Object.fromEntries(added.map(uid => [uid, true])) }));
    if (typeof window !== 'undefined') {
      const target = added[added.length - 1];
      window.requestAnimationFrame(() => {
        document.querySelector<HTMLInputElement>(`[data-field-card-uid="${CSS.escape(target)}"] input[data-field-label-input]`)?.focus();
      });
    }
  }, [subRowUids]);

  const lastSubExpandSeqRef = useRef(expandCommand?.seq ?? 0);
  useEffect(() => {
    if (!expandCommand || expandCommand.seq === lastSubExpandSeqRef.current) return;
    lastSubExpandSeqRef.current = expandCommand.seq;
    setSubExpandedByUid(Object.fromEntries(subRowUids.map(uid => [uid, expandCommand.open])));
  }, [expandCommand, subRowUids]);

  const candidateConditions = Array.from(
    new Map([...rootFields, ...siblings].filter(s => s.key !== field.key).map(s => [s.key, s])).values(),
  );
  const tabItems: AdminTabItem<FieldEditorTab>[] = [
    { id: 'general', label: __("General"), badge: myIssue?.tab === 'general' || hasChildIssue ? '!' : undefined, badgeTone: 'danger' },
    { id: 'validation', label: __("Validation"), badge: myIssue?.tab === 'validation' ? '!' : undefined, badgeTone: 'danger' },
    { id: 'presentation', label: __("Presentation & Access"), badge: myIssue?.tab === 'presentation' ? '!' : undefined, badgeTone: 'danger' },
    { id: 'conditions', label: __("Conditional Logic") },
  ];
  const fieldTypeLabel = DATA_FIELD_TYPES.find(ft => ft.type === field.type)?.label;

  return (
    <article draggable={Boolean(!disabled && onDragStart)} onDragStart={onDragStart} onDragOver={onDragOver} onDrop={onDrop}
      data-field-card-uid={cardUid} data-field-path={myPath} data-testid={`field-builder-card-${field.key}`}
      className={`rounded-lg border bg-white ${myIssue || hasDescendantIssue ? 'border-rose-400 ring-1 ring-rose-300' : 'border-zinc-200'}`}>
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2.5">
        <div className="flex min-w-0 items-center gap-2">
          {onDragStart && <span className="cursor-grab select-none text-zinc-400" aria-hidden="true">⋮⋮</span>}
          <AdminButton type="button" variant="ghost" size="sm" aria-expanded={expanded} onClick={toggleExpanded}
            className="h-auto min-w-0 flex-wrap justify-start whitespace-normal [overflow-wrap:anywhere] gap-2 px-1.5 py-1 text-left text-xs font-semibold text-zinc-900 hover:text-od-accent">
            <span>{field.label || __("Untitled field")}</span>
            <code className="min-w-0 whitespace-normal rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[11px] font-normal text-zinc-600">{field.key}</code>
            <span className="rounded bg-od-accent-soft px-1.5 py-0.5 text-[11px] font-medium text-od-accent">{fieldTypeLabel ? __(fieldTypeLabel) : field.type}</span>
            {field.required && <span className="text-rose-600">*</span>}
          </AdminButton>
        </div>

        <div className="flex flex-wrap items-center gap-1">
          <AdminButton type="button" variant="secondary" size="sm" disabled={disabled || index === 0}
            aria-label={__("Move field {{value1}} up", { value1: field.label })} onClick={() => onMove(-1)} className="w-8 px-0">↑</AdminButton>
          <AdminButton type="button" variant="secondary" size="sm" disabled={disabled || index === total - 1}
            aria-label={__("Move field {{value1}} down", { value1: field.label })} onClick={() => onMove(1)} className="w-8 px-0">↓</AdminButton>
          <AdminButton type="button" variant="secondary" size="sm" disabled={disabled} onClick={onDuplicate}>{__("Duplicate")}</AdminButton>
          <AdminButton type="button" variant="danger" size="sm" disabled={disabled} onClick={onRemove}>{__("Delete")}</AdminButton>
        </div>
      </div>

      <span className="sr-only" aria-live="polite">{liveStatus}</span>

      {expanded && (
        <div className="space-y-3 border-t border-zinc-100 bg-zinc-50/40 p-3">
          {myIssue && <AdminAlert tone="error" data-testid={`field-validation-error-${myPath}`}>{myIssue.message}</AdminAlert>}

          <AdminTabs tabs={tabItems} activeId={tab} onChange={setTab} ariaLabel={__("Field setting sections")} wrap />

          {tab === 'general' && (
            <div className="space-y-3">
              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Field label *")}</span>
                  <input type="text" data-field-label-input="1" className={ADMIN_CONTROL_CLASS} value={field.label} disabled={disabled} maxLength={100}
                    onChange={e => {
                      const label = e.target.value;
                      if (!keyManuallyEdited && label.trim()) {
                        update({ label, key: uniqueFieldKey(snakeKeyFromLabel(label), siblings.filter(sibling => sibling !== field)) });
                      } else {
                        update({ label });
                      }
                    }} />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Field key *")}</span>
                  <input type="text" className={`${ADMIN_CONTROL_CLASS} font-mono`} value={field.key} disabled={disabled} maxLength={64}
                    onChange={e => { setKeyManuallyEdited(true); update({ key: e.target.value }); }} />
                </label>
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Field type")}</span>
                  <select className={ADMIN_CONTROL_CLASS} value={field.type} disabled={disabled}
                    onChange={e => {
                      const nextType = e.target.value as FieldType;
                      const fresh = createBlankFieldSpec(siblings, adminOnlyLocation, nextType, depth === 0 ? domain : 'content');
                      const nextUiOnly = nextType === 'tab' || nextType === 'accordion' || nextType === 'message';
                      onChange({
                        ...fresh, key: field.key, label: field.label, width: field.width,
                        required: nextUiOnly ? undefined : field.required,
                        instructions: field.instructions, placeholder: field.placeholder, conditions: field.conditions,
                        ...(nextUiOnly ? {} : {
                          acl: field.acl ?? fresh.acl,
                          ...(domain === 'options_page' && depth === 0 ? { public: field.public ?? fresh.public ?? false } : {}),
                        }),
                      });
                    }}>
                    {FIELD_TYPE_GROUPS.map(([groupName, groupItems]) => (
                      <optgroup key={groupName} label={__(groupName)}>
                        {groupItems.map(ft => <option key={ft.type} value={ft.type}>{__(ft.label)}</option>)}
                      </optgroup>
                    ))}
                  </select>
                </label>
              </div>

              {!isUiOnly && (
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Instructions")}</span>
                    <input type="text" className={ADMIN_CONTROL_CLASS} value={field.instructions ?? ''} disabled={disabled} maxLength={300}
                      onChange={e => update({ instructions: e.target.value || undefined })} />
                  </label>
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Placeholder")}</span>
                    <input type="text" className={ADMIN_CONTROL_CLASS} value={field.placeholder ?? ''} disabled={disabled} maxLength={120}
                      onChange={e => update({ placeholder: e.target.value || undefined })} />
                  </label>
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Default value (string or JSON)")}</span>
                    <input type="text" className={`${ADMIN_CONTROL_CLASS} font-mono`} disabled={disabled}
                      value={field.default === undefined ? '' : typeof field.default === 'string' ? field.default : JSON.stringify(field.default)}
                      onChange={e => {
                        const raw = e.target.value;
                        if (raw === '') { update({ default: undefined }); return; }
                        if (field.type === 'boolean') { update({ default: raw === 'true' }); return; }
                        if (field.type === 'number' || field.type === 'range') {
                          const num = Number(raw);
                          update({ default: Number.isFinite(num) ? num : raw });
                          return;
                        }
                        try {
                          if ((raw.startsWith('{') && raw.endsWith('}')) || (raw.startsWith('[') && raw.endsWith(']'))) {
                            update({ default: JSON.parse(raw) });
                            return;
                          }
                        } catch { /* Keep partial JSON input until complete. */ }
                        update({ default: raw });
                      }} />
                  </label>
                </div>
              )}

              {hasOptions && (
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                  <FieldChoicesEditor options={field.options ?? []} disabled={disabled} onChange={options => update({ options })} />
                  <div className="space-y-2">
                    <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                      <span>{__("Dynamic options source")}</span>
                      <select className={ADMIN_CONTROL_CLASS} value={field.options_source ?? ''} disabled={disabled}
                        onChange={e => update({ options_source: (e.target.value || undefined) as SelectOptionsSource | undefined })}>
                        <option value="">{__("Static choices above")}</option>
                        {(['menus', 'menu_slots', 'contact_forms', 'content_types', 'taxonomies', 'template_parts', 'patterns'] as const).map(src => (
                          <option key={src} value={src}>{__(OPTIONS_SOURCE_LABELS[src])}</option>
                        ))}
                      </select>
                    </label>
                    {field.type === 'select' && (
                      <div className="flex flex-wrap gap-3 text-xs text-zinc-700">
                        <label className="inline-flex items-center gap-1.5">
                          <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={Boolean(field.multiple)} disabled={disabled}
                            onChange={e => update({ multiple: e.target.checked })} />
                          <span>{__("Multiple select")}</span>
                        </label>
                        <label className="inline-flex items-center gap-1.5">
                          <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} checked={Boolean(field.allow_null)} disabled={disabled}
                            onChange={e => update({ allow_null: e.target.checked })} />
                          <span>{__("Allow empty option")}</span>
                        </label>
                      </div>
                    )}
                  </div>
                </div>
              )}

              {field.type === 'richtext' && (
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                  <span>{__("Rich text toolbar")}</span>
                  <select className={ADMIN_CONTROL_CLASS} value={field.toolbar ?? 'standard'} disabled={disabled}
                    onChange={e => update({ toolbar: e.target.value as RichTextToolbar })}>
                    <option value="standard">{__("Standard")}</option>
                    <option value="minimal">{__("Minimal")}</option>
                  </select>
                </label>
              )}

              {(field.type === 'entry_ref' || field.type === 'term_ref') && (
                <FieldRelationalSettings field={field} disabled={disabled} canSyncEntryTerms={canSyncEntryTerms}
                  contentTypes={contentTypes} taxonomies={taxonomies} onUpdate={update} />
              )}

              {field.type === 'boolean' && (
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("True label")}</span>
                    <input type="text" className={ADMIN_CONTROL_CLASS} value={field.on_label ?? ''} disabled={disabled}
                      onChange={e => update({ on_label: e.target.value || undefined })} />
                  </label>
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("False label")}</span>
                    <input type="text" className={ADMIN_CONTROL_CLASS} value={field.off_label ?? ''} disabled={disabled}
                      onChange={e => update({ off_label: e.target.value || undefined })} />
                  </label>
                </div>
              )}

              {field.type === 'message' && (
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-[140px_1fr]">
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Tone")}</span>
                    <select className={ADMIN_CONTROL_CLASS} value={field.tone ?? 'info'} disabled={disabled}
                      onChange={e => update({ tone: e.target.value as MessageTone })}>
                      <option value="info">{__("Information")}</option>
                      <option value="warning">{__("Warning")}</option>
                      <option value="neutral">{__("Neutral")}</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Message text")}</span>
                    <input type="text" className={ADMIN_CONTROL_CLASS} value={field.body ?? ''} disabled={disabled}
                      onChange={e => update({ body: e.target.value || undefined })} />
                  </label>
                </div>
              )}

              <FieldAdvancedSettings field={field} section="general" disabled={disabled} onChange={update} />

              {isContainer && depth < 4 && (
                <div className="space-y-2 rounded-lg border border-zinc-200 bg-white p-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-zinc-800">{__("Nested sub-fields")} ({subfields.length})</span>
                    <AdminButton type="button" variant="secondary" size="sm" disabled={disabled} onClick={() => {
                      update({ fields: [...subfields, createBlankFieldSpec(subfields, adminOnlyLocation)] });
                      setLiveStatus(__("Added sub-field."));
                    }}>
                      {__("+ Add sub-field")}
                    </AdminButton>
                  </div>
                  <div className="space-y-2">
                    {subfields.map((sub, subIdx) => {
                      const subUid = subRowUids[subIdx];
                      const subOpen = subExpandedByUid[subUid] ?? (!subMountedRef.current ? false : true);
                      return (
                        <FieldSpecEditorCard
                          key={subUid} cardUid={subUid} fieldPath={`${myPath}.${subIdx}`} field={sub} index={subIdx}
                          total={subfields.length} siblings={subfields} rootFields={rootFields} domain={domain} location={location}
                          adminOnlyLocation={adminOnlyLocation} depth={depth + 1} disabled={disabled} expanded={subOpen}
                          onToggleExpanded={() => setSubExpandedByUid(prev => ({ ...prev, [subUid]: !subOpen }))}
                          expandCommand={expandCommand} validationErrors={validationErrors} forceRevealSeq={forceRevealSeq}
                          contentTypes={contentTypes} taxonomies={taxonomies}
                          onChange={nextSub => update({ fields: subfields.map((s, i) => (i === subIdx ? nextSub : s)) })}
                          onMove={d => update({ fields: moveArrayItem(subfields, subIdx, subIdx + d) })}
                          onDuplicate={() => {
                            const clone = structuredClone(sub);
                            clone.key = uniqueFieldKey(`${sub.key}_copy`, subfields);
                            clone.label = `${sub.label} (Copy)`;
                            update({ fields: [...subfields.slice(0, subIdx + 1), clone, ...subfields.slice(subIdx + 1)] });
                            setLiveStatus(__("Duplicated sub-field {{value1}}.", { value1: sub.key }));
                          }}
                          onRemove={() => update({ fields: subfields.filter((_, i) => i !== subIdx) })}
                        />
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          )}

          {tab === 'validation' && !isUiOnly && (
            <FieldAdvancedSettings field={field} section="validation" disabled={disabled} onChange={update} />
          )}
          {tab === 'validation' && isUiOnly && (
            <p className="text-xs text-zinc-500">{__("UI layout elements do not store data or run validation.")}</p>
          )}
          {tab === 'presentation' && (
            <FieldPresentationTab field={field} domain={domain} depth={depth} isUiOnly={isUiOnly}
              adminOnlyLocation={adminOnlyLocation} disabled={disabled} onUpdate={update} onUpdateAcl={updateAcl} />
          )}
          {tab === 'conditions' && (
            <FieldConditionalLogicEditor conditions={field.conditions} candidateFields={candidateConditions}
              disabled={disabled} onChange={next => update({ conditions: next })} />
          )}
        </div>
      )}
    </article>
  );
};
