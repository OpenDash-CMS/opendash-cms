import { AccordionBindingFields, accordionControls } from './AccordionBindingFields.tsx';
import { applyStudioContextualFieldPolicy, organizeLayoutBlockFields } from './layoutFieldPolicy.ts';
import { SectionHeightControl } from './SectionHeightControl.tsx';
import { listTransition } from './document/listTransition.ts';
import { inheritMetadataDisplay } from '../i18n/metadata.ts';
import { policySource, resolveInspectorPolicyPlacement, setPolicy } from './document/nodePolicy.ts';
import { normalizeFooterContactProps } from './document/component_expansion.ts';
import type { TemplateEditPolicy } from '../api/studio.ts';
import { useAdminConfirm } from '../components/AdminConfirmProvider.tsx';
import React, { useEffect, useState } from 'react';
import { UnifiedFieldForm } from '../fields/UnifiedFieldForm.tsx';
import { __ } from '../i18n/index.tsx';
import type { BlockCatalogItemDto } from '../types.ts';
import {
  type BuilderDocument,
  type BuilderViewport,
  ENTRY_CARD_DISPLAY_KEYS,
  type NodeMeta,
  canDeleteNode,
  findActiveCatalogItem,
  findEnclosingList,
  hasLockedAncestor,
  isInsideLoopItem,
  isLockedNode,
  locate,
  nodeTitle,
  nodeTypeTitle,
  pruneEmptyFieldSetAccordions,
} from './document.ts';

export interface BuilderInspectorProps {
  document: BuilderDocument;
  selectedId: string | null;
  blockSchemas: BlockCatalogItemDto[];
  csrfToken: string;
  viewport: BuilderViewport;
  contextTypeKey?: string | null;
  locale?: string | null;
  siteTimezone?: string;
  requiresContentSlot?: boolean;
  editPolicy?: TemplateEditPolicy | null;
  effectiveSources?: Record<string, unknown>;
  hideHeader?: boolean;
  hideDeleteButton?: boolean;
  onChangeProps: (id: string, nextProps: Record<string, unknown>) => void;
  onSavePolicy?: import('./document/nodePolicy.ts').PolicySave;
  onChangeMeta: (id: string, patch: Partial<NodeMeta>) => void;
  onToggleListLoopItem?: (listId: string, enable: boolean) => void;
  onDelete?: (id: string) => void;
  onApiError?: (error: unknown, fallback: string) => void;
}

export const BuilderInspector: React.FC<BuilderInspectorProps> = ({
  document,
  selectedId,
  blockSchemas,
  csrfToken,
  viewport,
  contextTypeKey,
  locale,
  siteTimezone,
  requiresContentSlot = false,
  editPolicy = null,
  effectiveSources = {},
  hideHeader = false,
  hideDeleteButton = false,
  onChangeProps,
  onSavePolicy,
  onChangeMeta,
  onToggleListLoopItem,
  onDelete,
  onApiError,
}) => {
  const confirmActionMessage = useAdminConfirm();
  const item = locate(document, selectedId);
  const node = item?.node;
  const [nameInput, setNameInput] = useState('');
  const [htmlIdInput, setHtmlIdInput] = useState('');
  const [classInput, setClassInput] = useState('');
  const [metaError, setMetaError] = useState<string | null>(null);

  useEffect(() => {
    setNameInput(node?.meta?.name ?? '');
    setHtmlIdInput(node?.meta?.html_id ?? '');
    setClassInput(node?.meta?.class_name ?? '');
    setMetaError(null);
  }, [node?.id, node?.meta?.name, node?.meta?.html_id, node?.meta?.class_name]);

  if (!item || !node) {
    return (
      <div className="p-4 text-xs text-zinc-500">
        {__("Select a block on the tree or canvas to edit its settings.")}
      </div>
    );
  }

  const normalizedContact = normalizeFooterContactProps(node.block_id, node.props ?? {});
  const locked = isLockedNode(node, blockSchemas) || hasLockedAncestor(document, node.id, blockSchemas);
  const source = policySource(document.blocks, node.id);
  const fixed = source?.meta?.edit_policy === 'locked';
  const schema = findActiveCatalogItem(blockSchemas, node.block_id)?.schema;
  const effectiveProps = node.props ?? {};
  const deletable = canDeleteNode(document, node.id, { requiresContentSlot, blockCatalog: blockSchemas });
  const inLoopItem = isInsideLoopItem(document, node.id);
  const enclosingList = findEnclosingList(document, node.id);
  const enclosingListType = typeof enclosingList?.node.props?.type_key === 'string'
    ? enclosingList.node.props.type_key.trim()
    : '';
  const effectiveContextTypeKey = enclosingListType || contextTypeKey || undefined;
  const parentNode = item.parentId ? locate(document, item.parentId)?.node ?? null : null;
  const isCustomListLoop = node.block_id === 'core/list'
    && Boolean(node.children?.some(c => c.block_id === 'core/loop-item'));
  const filteredFields = schema
    ? (isCustomListLoop
        ? pruneEmptyFieldSetAccordions(schema.fields.filter(f => !ENTRY_CARD_DISPLAY_KEYS.has(f.key)))
        : schema.fields)
    : [];
  const baseFields = filteredFields.filter(
    field => node.block_id !== 'core/accordion' || !accordionControls.has(field.key),
  );
  const contextualPolicy = applyStudioContextualFieldPolicy({
    node,
    parentNode,
    fields: baseFields,
    editPolicy,
    isRoot: item.parentId === null,
  });
  const tagHint = contextualPolicy.tagRestrictionReason === 'nested_only_section'
    ? __("Only <section> is permitted for nested or restricted sections.")
    : contextualPolicy.tagRestrictionReason === 'policy_restricted'
      ? __("Tag options are restricted by the current template policy.")
      : undefined;
  const labeledFields = contextualPolicy.fields.map(field =>
    node.block_id === 'core/image' && field.key === 'fetchpriority'
      ? inheritMetadataDisplay({...field, instructions: __('Use high priority only for an important image. Lazy loading cannot use high priority.')}, field)
      : field.key === 'tag' && tagHint
      ? inheritMetadataDisplay({ ...field, instructions: tagHint }, field)
      : field,
  );
  const visibleFields = organizeLayoutBlockFields(node.block_id, labeledFields, {
    backgroundOverlay: __("Background & Overlay"),
    borderEffects: __("Border & Effects"),
    htmlTagSticky: __("HTML Tag & Sticky"),
    mobileOrder: __("Mobile & Order"),
    gridPosition: __("Grid Position"),
    surfaceRadius: __("Surface & Radius"),
    stickyLayer: __("Sticky & Layer"),
    surfaceBox: __("Surface & Box"),
    spacing: __("Spacing"),
  });
  const readOnlyFieldKeys = contextualPolicy.tagDisabled ? new Set(['tag']) : undefined;
  const sectionHeightSlot = contextualPolicy.hasSectionHeightControls ? (
    <SectionHeightControl
      nodeId={node.id}
      props={effectiveProps}
      viewport={viewport}
      onChange={nextProps => onChangeProps(node.id, nextProps)}
    />
  ) : null;
  const injectSectionHeightInline = Boolean(sectionHeightSlot && visibleFields.some(f => f.key === 'spacing_y'));

  const commitTextMeta = (
    field: 'name' | 'html_id' | 'class_name',
    rawValue: string,
    finalTrim: boolean,
  ): void => {
    const trimmed = rawValue.trim();
    if (!finalTrim && rawValue !== rawValue.trimEnd()) return;
    if (field === 'html_id' && trimmed && !/^[a-zA-Z0-9_-]{1,64}$/.test(trimmed)) {
      setMetaError(__("HTML ID may only contain letters, numbers, '-' or '_' (max 64)."));
      return;
    }
    if (field === 'class_name' && trimmed && (!/^[a-zA-Z0-9 _\-:/.[\]%#!(),]{1,256}$/.test(trimmed) || /url\(/i.test(trimmed))) {
      setMetaError(__("CSS classes must be valid ASCII utility tokens without 'url(' (max 256)."));
      return;
    }
    setMetaError(null);
    onChangeMeta(node.id, { [field]: trimmed });
  };

  const visibility = node.meta?.visibility ?? {};
  const toggleVisibility = (key: 'hide_desktop' | 'hide_tablet' | 'hide_mobile', checked: boolean): void => {
    onChangeMeta(node.id, { visibility: { ...visibility, [key]: checked } });
  };
  const policyPlacement = resolveInspectorPolicyPlacement({
    locked,
    hasSchema: Boolean(schema),
    sourceId: source?.id ?? null,
    nodeId: node.id,
    fixed,
    hasSavePolicy: Boolean(onSavePolicy),
  });
  const policySelector = onSavePolicy ? (
    <label className="block text-xs font-medium text-zinc-800">{__("Editing policy")}
      <select
        className="mt-1 w-full rounded border border-zinc-300 bg-white p-2 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
        value={node.meta?.edit_policy ?? ''}
        onChange={event => onSavePolicy(setPolicy(document, node.id, event.target.value as 'structure' | 'locked' | ''))}
      >
        <option value="">{__("Inherit")}</option>
        <option value="structure">{__("Protect structure")}</option>
        <option value="locked">{__("Lock entire block")}</option>
      </select>
      <span className="mt-1 block font-normal text-zinc-500">{__("Changing this setting saves it immediately.")}</span>
    </label>
  ) : null;

  return (
    <div className="min-w-0 bg-white">
      {!hideHeader && (
        <div className="flex items-start justify-between gap-2 border-b border-zinc-200 px-3 py-2.5">
          <div className="min-w-0">
            <h3 className="truncate text-sm font-semibold text-zinc-900">{nodeTitle(item, blockSchemas)}</h3>
            <p className="truncate font-mono text-[11px] text-zinc-500">{node.block_id}</p>
          </div>
          {!hideDeleteButton && onDelete && deletable && (
            <button
              type="button"
              onClick={() => onDelete(node.id)}
              className="shrink-0 rounded border border-rose-200 px-2 py-1 text-xs font-medium text-rose-700 hover:bg-rose-50"
            >
              {__("Delete")}
            </button>
          )}
        </div>
      )}

      {(policyPlacement.showTopBanner || policyPlacement.showTopSelector) && (
        <div className="space-y-2 border-b border-zinc-200 bg-zinc-50/60 px-3 py-2.5 text-xs text-zinc-700">
          {policyPlacement.showTopBanner && source && (
            <p>
              {fixed
                ? __("Locked by {{name}}", { name: source.meta?.name || source.id })
                : __("Structure protected by {{name}}. Content and styles remain editable.", { name: source.meta?.name || source.id })}
            </p>
          )}
          {policyPlacement.showTopSelector && policySelector}
        </div>
      )}
      {fixed && !locked ? null : locked || !schema ? (
        <div className="space-y-2.5 border-b border-zinc-200 bg-amber-50/70 px-3 py-2.5">
          <div className="text-xs text-amber-900">
            {__("This block belongs to an inactive or unavailable provider and is preserved read-only.")}
          </div>
          {node.props && Object.keys(node.props).length > 0 && (
            <pre className="max-h-60 overflow-auto rounded border border-zinc-200 bg-white p-2 font-mono text-[11px] text-zinc-700">
              {JSON.stringify(node.props, null, 2)}
            </pre>
          )}
        </div>
      ) : (
        <>
          {node.block_id === 'core/list' && onToggleListLoopItem && (
            <div className="border-b border-zinc-200 bg-white px-3 py-2.5">
              <button
                type="button"
                data-testid="studio-list-loop-toggle"
                onClick={async () => { if (!isCustomListLoop || await confirmActionMessage(__("Revert to default cards and discard the customized card layout?"))) onToggleListLoopItem(node.id, !isCustomListLoop); }}
                className="w-full rounded border border-zinc-300 bg-white px-2.5 py-1.5 text-xs font-medium text-zinc-800 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent"
              >
                {isCustomListLoop ? __("Revert to default cards") : __("Customize each card (Add Loop Item)")}
              </button>
            </div>
          )}

          {normalizedContact && <div role="status" className="border-b border-amber-200 bg-amber-50 px-3 py-2.5 text-xs text-amber-950">
            <p>{__('This retained Footer uses a separate contact label. Move its current label into the link to edit it in one place.')}</p>
            <button type="button" className="mt-2 rounded border border-amber-300 bg-white px-2 py-1 text-xs font-medium hover:bg-amber-100" onClick={() => onChangeProps(node.id, normalizedContact)}>{__('Use the link label and keep appearance')}</button>
          </div>}
          {node.block_id === 'core/image' && visibleFields.some(field => field.key === 'fetchpriority') && (
            <label className="block border-b border-zinc-200 p-3 text-xs">
              {__('Image priority')}
              <select className="mt-1 w-full rounded-md border border-zinc-300 bg-white px-2 py-2"
                value={effectiveProps.loading === 'lazy' ? 'lazy' : effectiveProps.fetchpriority === 'high' ? 'high' : effectiveProps.loading === 'eager' || effectiveProps.fetchpriority === 'low' ? 'custom' : 'auto'}
                onChange={event => {
                  const next = { ...effectiveProps };
                  delete next.loading;
                  delete next.fetchpriority;
                  if (event.target.value === 'lazy') next.loading = 'lazy';
                  if (event.target.value === 'high') Object.assign(next, {loading:'eager', fetchpriority:'high'});
                  onChangeProps(node.id, next);
                }}>
                <option value="auto">{__('Auto')}</option>
                <option value="high">{__('Eager · High')}</option>
                <option value="lazy">{__('Lazy')}</option>
                <option disabled value="custom">{__('Custom')}</option>
              </select>
            </label>
          )}
          {node.block_id === 'core/accordion' && (
            <div className="border-b border-zinc-200 bg-white px-3 py-2.5">
              <AccordionBindingFields key={node.id} values={effectiveProps}
                typeKey={inLoopItem ? undefined : effectiveContextTypeKey}
                change={values => onChangeProps(node.id, values)} />
            </div>
          )}
          {contextualPolicy.hasSectionHeightControls && !injectSectionHeightInline && (
            <div className="border-b border-zinc-200 bg-white px-3 py-2.5">{sectionHeightSlot}</div>
          )}
          {contextualPolicy.legacyRowHAlign && (
            <div className="flex items-center justify-between gap-2 border-b border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-950" data-testid="studio-legacy-row-halign">
              <span className="min-w-0 truncate">{__("Legacy horizontal alignment: {{value}}", { value: contextualPolicy.legacyRowHAlign })}</span>
              <button
                type="button"
                onClick={() => {
                  const next = { ...effectiveProps };
                  delete next.h_align;
                  onChangeProps(node.id, next);
                }}
                className="shrink-0 rounded border border-amber-300 bg-white px-2 py-0.5 text-[11px] font-medium text-amber-950 hover:bg-amber-100"
              >
                {__("Reset")}
              </button>
            </div>
          )}
          {visibleFields.length > 0 ? (
            <>{filteredFields.filter(field => field.key === 'source' || field.key.endsWith('_source')).map(field => {
        if ((effectiveProps[field.key] ?? field.default) !== 'theme') return null;
        const key = field.key === 'source' ? String(effectiveProps.role ?? '') : field.key.slice(0, -7);
        const value = effectiveSources[key];
        const text = typeof value === 'string' ? value : typeof value === 'boolean' ? String(value) : value && typeof value === 'object' ? String((value as Record<string, unknown>).label ?? (value as Record<string, unknown>).title ?? (value as Record<string, unknown>).url ?? '') : '';
        return text ? <p key={field.key} className="border-b border-zinc-200 bg-zinc-50/60 px-3 py-2 text-xs text-zinc-600">{__('Theme default')}: {text}</p> : null;
      })}
      <UnifiedFieldForm key={`${node.id}:${locale ?? ""}`}
              nodeKey={JSON.stringify([node.id, node.block_id, locale])}
              fields={visibleFields}
              context="studio_block"
              layoutMode="sidebar"
              viewport={viewport}
              values={effectiveProps}
              readOnlyKeys={readOnlyFieldKeys}
              injectedControl={injectSectionHeightInline && sectionHeightSlot ? { afterKey: 'spacing_y', node: sectionHeightSlot } : undefined}
              onChange={nextProps => onChangeProps(node.id, listTransition(node.block_id, effectiveProps, nextProps))}
              csrfToken={csrfToken}
              siteTimezone={siteTimezone}
              contextTypeKey={effectiveContextTypeKey}
              locale={locale ?? undefined}
              onApiError={onApiError ?? (() => {})}
            /></>
          ) : (
            <p className="px-3 py-3 text-xs text-zinc-500">{__("This block has no configurable fields.")}</p>
          )}

          <details className="group border-t border-b border-zinc-200 bg-white">
            <summary className="flex min-h-9 cursor-pointer list-none items-center gap-1.5 px-3 py-2 text-xs font-semibold text-zinc-900 select-none hover:bg-zinc-50 [&::-webkit-details-marker]:hidden">
              <span aria-hidden="true" className="w-3 shrink-0 font-mono text-[11px] text-zinc-500 transition-transform group-open:rotate-90">▸</span>
              <span>{__("Block attributes & visibility")}</span>
            </summary>
            <div className="space-y-3 border-t border-zinc-100 bg-zinc-50/40 px-3 py-3">
              {metaError && (
                <p className="rounded border border-rose-200 bg-rose-50 px-2 py-1 text-[11px] text-rose-700">
                  {metaError}
                </p>
              )}
              <label className="block space-y-1 text-xs">
                <span className="font-medium text-zinc-700">{__("Custom label")}</span>
                <input
                  type="text"
                  maxLength={80}
                  value={nameInput}
                  placeholder={nodeTypeTitle(item, blockSchemas)}
                  onChange={e => { setNameInput(e.target.value); commitTextMeta('name', e.target.value, false); }}
                  onBlur={() => commitTextMeta('name', nameInput, true)}
                  className="w-full rounded border border-zinc-300 bg-white px-2 py-1 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                />
              </label>
              {!inLoopItem && (
                <label className="block space-y-1 text-xs">
                  <span className="font-medium text-zinc-700">{__("HTML anchor ID")}</span>
                  <input
                    type="text"
                    maxLength={64}
                    value={htmlIdInput}
                    placeholder="hero-section"
                    onChange={e => { setHtmlIdInput(e.target.value); commitTextMeta('html_id', e.target.value, false); }}
                    onBlur={() => commitTextMeta('html_id', htmlIdInput, true)}
                    className="w-full rounded border border-zinc-300 bg-white px-2 py-1 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                  />
                </label>
              )}
              <label className="block space-y-1 text-xs">
                <span className="font-medium text-zinc-700">{__("CSS classes")}</span>
                <input
                  type="text"
                  maxLength={256}
                  value={classInput}
                  placeholder="my-card shadow-sm"
                  onChange={e => { setClassInput(e.target.value); commitTextMeta('class_name', e.target.value, false); }}
                  onBlur={() => commitTextMeta('class_name', classInput, true)}
                  className="w-full rounded border border-zinc-300 bg-white px-2 py-1 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                />
              </label>
              <div className="space-y-1.5 pt-1">
                <span className="block text-xs font-medium text-zinc-700">{__("Responsive visibility")}</span>
                <div className="grid grid-cols-3 gap-2 text-[11px] text-zinc-700">
                  {([
                    ['hide_desktop', __("Hide desktop")],
                    ['hide_tablet', __("Hide tablet")],
                    ['hide_mobile', __("Hide mobile")],
                  ] as const).map(([key, label]) => (
                    <label key={key} className="flex items-center gap-1.5">
                      <input
                        type="checkbox"
                        className="accent-od-accent"
                        checked={Boolean(visibility[key])}
                        onChange={e => toggleVisibility(key, e.target.checked)}
                      />
                      <span>{label}</span>
                    </label>
                  ))}
                </div>
              </div>
              {policyPlacement.showDetailsSelector && (
                <div className="border-t border-zinc-200 pt-2.5">
                  {policySelector}
                </div>
              )}
            </div>
          </details>
        </>
      )}
    </div>
  );
};
