import { FieldScope, useFieldUiState } from './fieldUiState.ts';
import { ResponsiveActions } from './controls/ResponsiveActions.tsx';
import { FieldShell } from './controls/FieldShell.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import { displayMetadata } from '../i18n/metadata.ts';
import React, { useEffect, useId, useMemo, useState } from 'react';
import {
  extractOwnViewportSpacing,
  normalizeStudioSpacingGroups,
  parseSpacingBox,
  patchResponsiveSpacingBox,
  resolveSpacingInheritedBox,
  STUDIO_SPACING_ACCORDION_KEY,
  summarizeSpacingGroup,
} from './spacingEdges.ts';
import { useI18n } from '../i18n/index.tsx';
import { evaluateConditions } from './conditions.ts';
import { FieldVariantContext, LEFT_LABEL_EXEMPT_TYPES } from './fieldControlTheme.ts';
import {
  responsiveState,
  isUiOnlyFieldType,
  readWidthColsClass,
  writeResponsiveValue,
} from './helpers.ts';
import type {
  FieldContext,
  FieldSpec,
  FieldSurfaceVariant,
  FieldViewport,
} from './types.ts';
import { NumberControl, RangeControl, TextControl, TextareaControl } from './controls/BasicControls.tsx';
import { SecretControl } from './controls/SecretControl.tsx';
import { RichTextControl } from './controls/RichTextControl.tsx';
import { MediaControl } from './controls/MediaControl.tsx';
import { GalleryControl } from './controls/GalleryControl.tsx';
import { LinkControl } from './controls/LinkControl.tsx';
import {
  BooleanControl,
  CheckboxGroupControl,
  RadioButtonsControl,
  SelectControl,
} from './controls/ChoiceControls.tsx';
import { ColorControl, IconPickerControl } from './controls/VisualControls.tsx';
import { DateControl, DateTimeControl, TimeControl } from './controls/DateTimeControls.tsx';
import { SpacingControl } from './controls/SpacingControl.tsx';
import { EntryRefControl, TermRefControl } from './controls/RelationalControls.tsx';
import { GroupControl, RepeaterControl } from './controls/StructureControls.tsx';
import {
  FieldAccordionGroup,
  FieldMessageBanner,
  FieldTabLayout,
  type TabGroupSection,
} from './controls/LayoutPrimitives.tsx';
export interface UnifiedFieldFormProps {
  nodeKey?: string;
  fields: readonly FieldSpec[];
  context: FieldContext;
  values: Record<string, unknown>;
  onChange: (next: Record<string, unknown>) => void;
  labelPlacement?: 'top' | 'left';
  variant?: FieldSurfaceVariant;
  richTextPresentation?: 'inline' | 'studio';
  layoutMode?: 'grid' | 'sidebar';
  viewport?: FieldViewport;
  siteTimezone?: string;
  csrfToken: string | null;
  contextTypeKey?: string | null;
  locale?: string | null;
  disabled?: boolean;
  readOnlyKeys?: ReadonlySet<string>;
  fieldErrors?: Record<string, string>;
  savedValues?: Record<string, unknown>;
  rootSpecs?: readonly FieldSpec[];
  rootValues?: Record<string, unknown>;
  bodyRichTextHideLabel?: boolean;
  bodyRichTextTrailingTab?: React.ReactNode;
  injectedControl?: { afterKey: string; node: React.ReactNode };
  onApiError: (error: unknown, fallback: string) => void;
}

type Segment =
  | { kind: 'grid'; items: FieldSpec[] }
  | { kind: 'accordion_group'; sections: Array<{ header: FieldSpec; items: FieldSpec[] }> };

function groupItemsIntoSegments(items: readonly FieldSpec[]): Segment[] {
  const segments: Segment[] = [];
  let gridBucket: FieldSpec[] = [];
  let accordionSections: Array<{ header: FieldSpec; items: FieldSpec[] }> = [];
  let currentAcc: { header: FieldSpec; items: FieldSpec[] } | null = null;

  const flushGrid = () => {
    if (gridBucket.length > 0) {
      segments.push({ kind: 'grid', items: gridBucket });
      gridBucket = [];
    }
  };
  const flushAccordions = () => {
    if (currentAcc) {
      accordionSections.push(currentAcc);
      currentAcc = null;
    }
    if (accordionSections.length > 0) {
      segments.push({ kind: 'accordion_group', sections: accordionSections });
      accordionSections = [];
    }
  };

  for (const item of items) {
    if (item.type === 'tab') {
      flushGrid();
      flushAccordions();
      continue;
    }
    if (item.type === 'accordion') {
      flushGrid();
      if (currentAcc) {
        accordionSections.push(currentAcc);
        currentAcc = null;
      }
      if (item.endpoint) {
        flushAccordions();
      } else {
        currentAcc = { header: item, items: [] };
      }
      continue;
    }

    if (currentAcc) {
      currentAcc.items.push(item);
    } else {
      flushAccordions();
      gridBucket.push(item);
    }
  }
  flushGrid();
  flushAccordions();
  return segments;
}

export const UnifiedFieldForm: React.FC<UnifiedFieldFormProps> = ({
  fields,
  nodeKey,
  context,
  values,
  onChange,
  labelPlacement = 'top',
  variant,
  layoutMode = 'grid',
  richTextPresentation,
  viewport = 'desktop',
  siteTimezone = 'UTC',
  csrfToken,
  contextTypeKey,
  locale,
  disabled = false,
  readOnlyKeys,
  fieldErrors,
  savedValues,
  rootSpecs,
  rootValues,
  bodyRichTextHideLabel = false,
  bodyRichTextTrailingTab,
  injectedControl,
  onApiError,
}) => {
  const { __, metadataEpoch } = useI18n();
  const idPrefix = useId();
  const [activeTabKey, setActiveTabKey] = useState<Record<string, string>>({});
  const { surface, openAccordions, setOpenAccordions } = useFieldUiState(nodeKey);
  const effectiveRootSpecs = rootSpecs ?? fields;
  const effectiveRootValues = rootValues ?? values;
  const effectiveVariant: FieldSurfaceVariant =
    variant ?? (context === 'studio_block' || layoutMode === 'sidebar' ? 'studio' : 'admin');

  const scopeRenderer = (
    scopeFields: readonly FieldSpec[],
    scopeValues: Record<string, unknown>,
    onScopeChange: (next: Record<string, unknown>) => void,
    scopeDisabled: boolean,
    fieldPathPrefix: string,
    statePrefix = fieldPathPrefix,
  ): React.ReactNode => {
    const preamble: FieldSpec[] = [];
    const tabSections: TabGroupSection[] = [];
    let currentTab: TabGroupSection | null = null;

    for (const item of scopeFields) {
      if (context !== 'studio_block' && item.type === 'tab') {
        const visibleTab = evaluateConditions(
          item.conditions,
          scopeFields,
          scopeValues,
          effectiveRootSpecs,
          effectiveRootValues,
        );
        if (!visibleTab) {
          currentTab = null;
          continue;
        }
        currentTab = { tab: item, items: [] };
        tabSections.push(currentTab);
      } else if (currentTab) {
        currentTab.items.push(item);
      } else {
        preamble.push(item);
      }
    }

    const renderFieldLeaf = (field: FieldSpec): React.ReactNode => {
      if (!evaluateConditions(field.conditions, scopeFields, scopeValues, effectiveRootSpecs, effectiveRootValues)) {
        return null;
      }

      if (field.type === 'message') {
        const spanClass = layoutMode === 'grid' ? 'col-span-full' : '';
        return (
          <div key={field.key} className={spanClass}>
            <FieldMessageBanner field={field} />
          </div>
        );
      }
      if (isUiOnlyFieldType(field.type)) {
        return null;
      }

      const fullKey = fieldPathPrefix ? `${fieldPathPrefix}.${field.key}` : field.key;
      const isFieldDisabled = scopeDisabled || disabled || Boolean(readOnlyKeys?.has(fullKey) || readOnlyKeys?.has(field.key));
      const rawValue = scopeValues[field.key];
      const savedVal = savedValues?.[field.key];
      const statePath = statePrefix ? statePrefix + '.' + field.key : field.key;
      const errMsg = fieldErrors?.[fullKey];

      const isResp = Boolean(field.responsive && context === 'studio_block');
      const responsive = isResp ? responsiveState(rawValue, viewport, field.default) : null;
      const effectiveVal = responsive ? responsive.current : rawValue ?? (context === 'studio_block' ? field.default : undefined);
      const commit = (next: unknown) => {
        const values = { ...scopeValues };
        if (isResp && next === undefined) delete values[field.key];
        else values[field.key] = next;
        onScopeChange(values);
      };
      const emitValue = (nextVal: unknown) => {
        if (!isResp) return commit(nextVal);
        const updated = writeResponsiveValue(rawValue, viewport, nextVal);
        commit(Object.keys(updated).length ? updated : undefined);
      };

      const renderControl = (): React.ReactNode => {
        switch (field.type) {
          case 'text':
          case 'email':
          case 'url':
            return <TextControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'textarea':
            return <TextareaControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'number':
            return (
              <NumberControl
                field={field}
                value={effectiveVal}
                disabled={isFieldDisabled}
                onChange={emitValue}
              />
            );
          case 'range':
            return (
              <RangeControl
                field={field}
                value={effectiveVal}
                disabled={isFieldDisabled}
                onChange={emitValue}
              />
            );
          case 'secret':
            if (context !== 'owner_settings' || fieldPathPrefix) return null;
            return (
              <SecretControl
                field={field}
                value={effectiveVal}
                savedValue={savedVal}
                disabled={isFieldDisabled}
                onChange={emitValue}
              />
            );
          case 'richtext':
            return (
              <RichTextControl
                presentation={richTextPresentation ?? (effectiveVariant === 'studio' ? 'studio' : 'inline')}
                csrfToken={csrfToken}
                field={field}
                value={effectiveVal}
                disabled={isFieldDisabled}
                hideLabel={field.key === 'body' ? bodyRichTextHideLabel : false}
                trailingTabAction={field.key === 'body' ? bodyRichTextTrailingTab : undefined}
                onChange={emitValue}
              />
            );
          case 'media':
            return (
              <MediaControl
                field={field}
                value={effectiveVal}
                csrfToken={csrfToken}
                disabled={isFieldDisabled}
                onChange={emitValue}
                onApiError={onApiError}
              />
            );
          case 'gallery':
            return (
              <GalleryControl
                field={field}
                value={effectiveVal}
                csrfToken={csrfToken}
                disabled={isFieldDisabled}
                onChange={emitValue}
                onApiError={onApiError}
              />
            );
          case 'link':
            return <LinkControl field={field} value={effectiveVal} locale={locale} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'select':
            return (
              <SelectControl
                field={field}
                value={effectiveVal}
                contextTypeKey={contextTypeKey}
                locale={locale}
                disabled={isFieldDisabled}
                onChange={emitValue}
                onApiError={onApiError}
              />
            );
          case 'checkbox':
            return <CheckboxGroupControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'radio_buttons':
            return (
              <RadioButtonsControl
                field={field}
                value={effectiveVal}
                disabled={isFieldDisabled}
                onChange={emitValue}
              />
            );
          case 'boolean':
            return <BooleanControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'color':
            return <ColorControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'icon':
            return <IconPickerControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'date':
            return <DateControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'datetime':
            return (
              <DateTimeControl
                field={field}
                value={effectiveVal}
                siteTimezone={siteTimezone}
                disabled={isFieldDisabled}
                onChange={emitValue}
              />
            );
          case 'time':
            return <TimeControl field={field} value={effectiveVal} disabled={isFieldDisabled} onChange={emitValue} />;
          case 'spacing':
            return (
              <SpacingControl
                field={field}
                value={isResp ? extractOwnViewportSpacing(rawValue, viewport) : parseSpacingBox(rawValue)}
                fallbackValue={isResp ? resolveSpacingInheritedBox(rawValue, viewport, field.default) : parseSpacingBox(field.default)}
                disabled={isFieldDisabled}
                onChange={nextBox => {
                  if (!isResp) {
                    commit(nextBox ?? {});
                    return;
                  }
                  commit(patchResponsiveSpacingBox(rawValue, viewport, nextBox));
                }}
              />
            );
          case 'entry_ref':
            return (
              <EntryRefControl
                field={field}
                value={effectiveVal}
                locale={locale}
                disabled={isFieldDisabled}
                onChange={emitValue}
                onApiError={onApiError}
              />
            );
          case 'term_ref':
            return (
              <TermRefControl
                field={field}
                value={effectiveVal}
                scopeValues={scopeValues}
                rootValues={effectiveRootValues}
                scopeSpecs={scopeFields}
                rootSpecs={effectiveRootSpecs}
                locale={locale}
                disabled={isFieldDisabled}
                onChange={emitValue}
                onApiError={onApiError}
              />
            );
          case 'group':
            return (
              <GroupControl
                field={field}
                value={effectiveVal}
                disabled={isFieldDisabled}
                fieldPathPrefix={fullKey}
                onChange={emitValue}
                renderNestedFields={({ fields: childFields, scopeValues: childVals, onScopeChange: onChildChange, disabled: childDis, fieldPathPrefix: childPrefix, rowId }) =>
                  scopeRenderer(childFields, childVals, onChildChange, Boolean(childDis), childPrefix, rowId ? statePath + '[' + rowId + ']' : statePath)
                }
              />
            );
          case 'repeater':
            return (
              <RepeaterControl
                field={field}
                value={effectiveVal}
                errors={fieldErrors}
                contextMaxItems={context === 'studio_block' ? 32 : 50}
                disabled={isFieldDisabled}
                fieldPathPrefix={fullKey}
                onChange={emitValue}
                renderNestedFields={({ fields: childFields, scopeValues: childVals, onScopeChange: onChildChange, disabled: childDis, fieldPathPrefix: childPrefix, rowId }) =>
                  scopeRenderer(childFields, childVals, onChildChange, Boolean(childDis), childPrefix, rowId ? statePath + '[' + rowId + ']' : statePath)
                }
              />
            );
          default:
            return null;
        }
      };

      const spanClass =
        layoutMode === 'grid' ? `col-span-1 ${readWidthColsClass(field.width)}` : '';
      const useLeftLabel =
        labelPlacement === 'left' && layoutMode !== 'sidebar' && !LEFT_LABEL_EXEMPT_TYPES.has(field.type);

      const shell = (
        <FieldShell key={field.key} path={fullKey} statePath={statePath} label={metadataLabel(field, 'label', field.label)}
          className={spanClass} leftLabel={useLeftLabel}
          hint={field.type !== 'group' && field.instructions ? metadataLabel(field, 'instructions', field.instructions) : undefined}
          error={errMsg}>
          {responsive && <ResponsiveActions state={responsive} viewport={viewport}
            disabled={isFieldDisabled} onReset={() => commit(responsive.afterReset)} />}
          {renderControl()}
        </FieldShell>
      );
      if (injectedControl && field.key === injectedControl.afterKey) {
        return (
          <React.Fragment key={field.key}>
            {shell}
            {injectedControl.node}
          </React.Fragment>
        );
      }
      return shell;
    };

    const hasFieldError = (field: FieldSpec) => {
      const path = fieldPathPrefix ? fieldPathPrefix + '.' + field.key : field.key;
      if (!fieldErrors || !evaluateConditions(field.conditions, scopeFields, scopeValues, effectiveRootSpecs, effectiveRootValues)) return false;
      return Object.keys(fieldErrors).some(key => key === path || key.startsWith(path + '.') || key.startsWith(path + '['));
    };
    const renderItemList = (items: readonly FieldSpec[], insideAccordion = false): React.ReactNode => {
      const normalizedItems = context === 'studio_block' && !fieldPathPrefix && !insideAccordion
        ? normalizeStudioSpacingGroups(items, __("Spacing"))
        : items;
      const flatStudioRoot = effectiveVariant === 'studio' && !fieldPathPrefix && !insideAccordion;
      const segments = groupItemsIntoSegments(normalizedItems);
      return (
        <div className={flatStudioRoot ? 'od-field-grid-scope' : 'od-field-grid-scope space-y-3'}>
          {segments.map((seg, idx) => {
            if (seg.kind === 'grid') {
              const rendered = seg.items.map(renderFieldLeaf).filter(Boolean);
              if (rendered.length === 0) return null;
              return (
                <div
                  key={`grid-${idx}`}
                  className={
                    layoutMode === 'grid'
                      ? 'grid grid-cols-1 gap-3 @min-[560px]/controls:grid-cols-12'
                      : flatStudioRoot
                        ? 'grid grid-cols-1 gap-3 px-1.5 py-3 @min-[260px]/controls:px-3'
                        : 'grid grid-cols-1 gap-3'
                  }
                >
                  {rendered}
                </div>
              );
            }

            const visibleSections = seg.sections.filter(s =>
              evaluateConditions(s.header.conditions, scopeFields, scopeValues, effectiveRootSpecs, effectiveRootValues),
            );
            if (visibleSections.length === 0) return null;
            const allowMulti = visibleSections.some(s => s.header.multi_expand);

            return (
              <div
                key={`acc-${idx}`}
                className={flatStudioRoot ? 'divide-y divide-zinc-200 border-t border-zinc-200' : 'space-y-2'}
              >
                {visibleSections.map(section => {
                  const accKey = `${statePrefix}:${section.header.key}`;
                  const hasError = section.items.some(hasFieldError);
                  const isOpen = hasError || (openAccordions[accKey] ?? Boolean(section.header.open_by_default));
                    const summaryText = section.header.key === STUDIO_SPACING_ACCORDION_KEY
                    ? summarizeSpacingGroup(section.items, scopeValues, viewport, {
                        unset: __("Unset"),
                        padding: __("Padding"),
                        margin: __("Margin"),
                      })
                    : undefined;
                  return (
                    <FieldAccordionGroup
                      key={section.header.key}
                      header={section.header}
                      open={isOpen}
                      hasError={hasError}
                      summary={summaryText}
                      variant={effectiveVariant}
                      onToggle={() => {
                        setOpenAccordions(prev => {
                          const next: Record<string, boolean> = { ...prev };
                          if (!allowMulti) {
                            for (const sib of visibleSections) {
                              next[`${statePrefix}:${sib.header.key}`] = false;
                            }
                          }
                          next[accKey] = !isOpen;
                          return next;
                        });
                      }}
                    >
                      {isOpen ? renderItemList(section.items, true) : null}
                    </FieldAccordionGroup>
                  );
                })}
              </div>
            );
          })}
        </div>
      );
    };

    const firstPlacement = tabSections[0]?.tab.placement ?? 'top';
    const resolvedActiveTab =
      tabSections.find(s => s.tab.key === activeTabKey[statePrefix])?.tab.key ?? tabSections.find(s => s.items.some(hasFieldError))?.tab.key ?? tabSections[0]?.tab.key ?? '';

    return (
      <div className={effectiveVariant === 'studio' ? '' : 'space-y-4'}>
        {preamble.length > 0 && renderItemList(preamble)}
        {tabSections.length > 0 && (
          <FieldTabLayout
            tabs={tabSections}
            activeKey={resolvedActiveTab}
            onSelect={key => setActiveTabKey(prev => ({ ...prev, [statePrefix]: key }))}
            idPrefix={`${idPrefix}-${fieldPathPrefix || 'root'}`}
            placement={layoutMode === 'sidebar' ? 'top' : firstPlacement}
            renderBody={section => renderItemList(section.items)}
          />
        )}
      </div>
    );
  };

  const errorSig = fieldErrors ? Object.keys(fieldErrors).sort().join('|') : '';
  useEffect(() => {
    if (!errorSig || !surface.current) return;
    const target = surface.current.querySelector<HTMLElement>('[aria-invalid="true"], input, select');
    target?.focus();
  }, [errorSig, surface]);

  const rendered = useMemo(
    () => scopeRenderer(displayMetadata(fields), values, onChange, disabled, ''),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [onChange, metadataEpoch, __, context, fields, values, richTextPresentation, layoutMode, viewport, siteTimezone, csrfToken, contextTypeKey, locale, disabled, readOnlyKeys, fieldErrors, savedValues, rootSpecs, rootValues, activeTabKey, openAccordions, labelPlacement, effectiveVariant, injectedControl],
  );
  return (
    <FieldVariantContext.Provider value={effectiveVariant}>
      <FieldScope.Provider value={nodeKey ? JSON.stringify([nodeKey, viewport]) : ''}>
        <div ref={surface} className="od-field-surface">{rendered}</div>
      </FieldScope.Provider>
    </FieldVariantContext.Provider>
  );
};
