import { metadataLabel } from '../../i18n/metadata.ts';
import React, { useEffect, useState } from 'react';
import { listContentTypes, type OwnedContentTypeWithSettings } from '../../api/content.ts';
import { listOptionsPages, type CustomOptionsPageDefinition } from '../../api/optionsPages.ts';
import { listTaxonomyDefinitions, type TaxonomyDefinition } from '../../api/taxonomy.ts';
import { getActiveThemeLayouts, getThemes, type ThemeLayoutCatalog } from '../../api/themes.ts';
import type {
  FieldGroupDomain,
  LocationOp,
  LocationParam,
  LocationRule,
  LocationRuleGroups,
} from '../content/types.ts';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { useRowUids } from '../../components/useRowUids.ts';
import { enumLabel } from '../../i18n/enumLabels.ts';
import { __, useI18n } from '../../i18n/index.tsx';
import { LocationChoicePicker, LocationRecordPicker } from './LocationValuePicker.tsx';
import { inferDomainFromLocation } from './fieldBuilderHelpers.ts';

const CONTROL =
  'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent';

export interface FieldTargetCatalog {
  contentTypes: OwnedContentTypeWithSettings[];
  taxonomies: TaxonomyDefinition[];
  layouts: ThemeLayoutCatalog | null;
  themeIds: string[];
  optionsPages: CustomOptionsPageDefinition[];
  loadError: string;
}

export async function loadFieldTargetCatalog(
  onError?: (cause: unknown, fallback: string) => void,
): Promise<FieldTargetCatalog> {
  let loadError = '';
  const failed = (cause: unknown) => {
    loadError = __("Could not load rule targets.");
    onError?.(cause, loadError);
  };
  const [cts, taxes, themeLayoutSnap, themesSnap, optPages] = await Promise.all([
    listContentTypes().catch(cause => { failed(cause); return []; }),
    listTaxonomyDefinitions().catch(cause => { failed(cause); return []; }),
    getActiveThemeLayouts().catch(cause => { failed(cause); return null; }),
    getThemes().catch(cause => { failed(cause); return null; }),
    listOptionsPages().catch(cause => { failed(cause); return []; }),
  ]);
  return {
    contentTypes: cts.filter(ct => ct.descriptor.key !== 'pattern' && ct.descriptor.key !== 'section'),
    taxonomies: taxes,
    layouts: themeLayoutSnap,
    themeIds: themesSnap ? Array.from(new Set(themesSnap.revisions.map(r => r.theme_id))) : [],
    optionsPages: optPages,
    loadError,
  };
}

interface LocationRulesBuilderProps {
  location: LocationRuleGroups;
  disabled?: boolean;
  catalog?: FieldTargetCatalog;
  onRetryCatalog?: () => void;
  onChange: (next: LocationRuleGroups) => void;
  onApiError?: (cause: unknown, fallback: string) => void;
}

function defaultRuleForDomain(domain: FieldGroupDomain): LocationRule {
  if (domain === 'term') return { param: 'taxonomy_term', op: 'eq', value: 'category' };
  if (domain === 'options_page') return { param: 'options_page', op: 'eq', value: 'site_global' };
  return { param: 'content_type', op: 'eq', value: 'post' };
}

function allowedParamsForDomain(domain: FieldGroupDomain): Array<{ param: LocationParam; label: string }> {
  if (domain === 'term') {
    return [{ param: 'taxonomy_term', label: __("Taxonomy Term Screen") }];
  }
  if (domain === 'options_page') {
    return [{ param: 'options_page', label: __("Options Page") }];
  }
  return [
    { param: 'content_type', label: __("Content Type") },
    { param: 'page_layout', label: __("Page Layout") },
    { param: 'custom_template', label: __("Custom Template") },
    { param: 'special_page', label: __("Special Page") },
    { param: 'entry_taxonomy', label: __("Entry Has Term") },
    { param: 'entry_id', label: __("Entry ID") },
    { param: 'user_role', label: __("User Role") },
  ];
}

const LocationRuleBranch: React.FC<{
  branch: LocationRule[];
  orIdx: number;
  totalBranches: number;
  domain: FieldGroupDomain;
  paramChoices: Array<{ param: LocationParam; label: string }>;
  disabled: boolean;
  catalog: FieldTargetCatalog;
  onUpdateBranch: (nextBranch: LocationRule[]) => void;
  onApiError?: (cause: unknown, fallback: string) => void;
}> = ({
  branch,
  orIdx,
  totalBranches,
  domain,
  paramChoices,
  disabled,
  catalog,
  onUpdateBranch,
  onApiError,
}) => {
  const ruleUids = useRowUids(branch);

  const renderValueControl = (rule: LocationRule, andIdx: number) => {
    const setValue = (val: string) =>
      onUpdateBranch(branch.map((r, i) => (i === andIdx ? { ...r, value: val } : r)));

    switch (rule.param) {
      case 'content_type':
        return (
          <LocationChoicePicker
            value={rule.value}
            disabled={disabled}
            onChange={setValue}
            choices={[
              ...(rule.op === 'eq' ? [{ value: 'all', label: __("All content types (all)") }] : []),
              ...catalog.contentTypes.map(ct => ({
                value: ct.descriptor.key,
                label: `${ct.descriptor.label} (${ct.descriptor.key})`,
              })),
            ]}
          />
        );
      case 'taxonomy_term':
        return (
          <LocationChoicePicker
            value={rule.value}
            disabled={disabled}
            onChange={setValue}
            choices={[
              ...(rule.op === 'eq' ? [{ value: 'all', label: __("All taxonomies (all)") }] : []),
              ...catalog.taxonomies.map(tax => ({ value: tax.key, label: `${tax.label} (${tax.key})` })),
            ]}
          />
        );
      case 'special_page':
        return (
          <select
            aria-label={__("Rule value")}
            className={CONTROL}
            value={rule.value}
            disabled={disabled}
            onChange={e => setValue(e.target.value)}
          >
            <option value="homepage">{__("Homepage (homepage)")}</option>
            <option value="posts_page">{__("Posts Page (posts_page)")}</option>
          </select>
        );
      case 'user_role':
        return (
          <select
            aria-label={__("Rule value")}
            className={CONTROL}
            value={rule.value}
            disabled={disabled}
            onChange={e => setValue(e.target.value)}
          >
            <option value="admin">{__("Administrator (admin)")}</option>
            <option value="editor">{__("Editor (editor)")}</option>
          </select>
        );
      case 'page_layout':
        return (
          <LocationChoicePicker
            value={rule.value}
            disabled={disabled}
            onChange={setValue}
            choices={(catalog.layouts?.page_layouts ?? []).map(item => ({ value: item.key, label: item.key }))}
          />
        );
      case 'custom_template':
        return (
          <LocationChoicePicker
            value={rule.value}
            disabled={disabled}
            onChange={setValue}
            choices={(catalog.layouts?.custom_templates ?? []).map(item => ({
              value: item.custom_key,
              label: item.custom_key,
            }))}
          />
        );
      case 'options_page':
        return (
          <LocationChoicePicker
            value={rule.value}
            disabled={disabled}
            onChange={setValue}
            choices={[
              { value: 'site_global', label: __("Site settings") },
              ...catalog.themeIds.map(id => ({ value: `theme:${id}`, label: `theme:${id}` })),
              ...catalog.optionsPages.map(page => ({
                value: `custom:${page.page_key}`,
                label: `${page.title} (${page.page_key})`,
              })),
            ]}
          />
        );
      case 'entry_taxonomy':
      case 'entry_id':
        return (
          <LocationRecordPicker
            kind={rule.param}
            value={rule.value}
            disabled={disabled}
            contentTypes={catalog.contentTypes}
            taxonomies={catalog.taxonomies}
            onChange={setValue}
            onApiError={onApiError}
          />
        );
    }
  };

  return (
    <div className="space-y-2 rounded-lg border border-zinc-200 bg-white p-3">
      <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
        <span>{orIdx === 0 ? __("Show this field group if") : __("OR")}</span>
        {totalBranches > 1 && (
          <AdminButton
            type="button"
            variant="ghost"
            size="sm"
            disabled={disabled}
            onClick={() => onUpdateBranch([])}
            className="h-7 px-2 text-xs text-rose-600 hover:bg-rose-50 hover:text-rose-700"
          >
            {__("Remove OR group")}
          </AdminButton>
        )}
      </div>

      {branch.map((rule, andIdx) => (
        <div
          key={ruleUids[andIdx]}
          className="grid grid-cols-1 items-start gap-2 sm:grid-cols-[minmax(0,170px)_minmax(0,130px)_minmax(0,1fr)_auto]"
        >
          <select
            aria-label={__("Location parameter")}
            className={CONTROL}
            value={rule.param}
            disabled={disabled}
            onChange={e => {
              const param = e.target.value as LocationParam;
              const defaultVal =
                param === 'content_type' ? 'post'
                  : param === 'taxonomy_term' ? 'category'
                    : param === 'options_page' ? 'site_global'
                      : param === 'special_page' ? 'homepage'
                        : param === 'user_role' ? 'admin'
                          : '';
              onUpdateBranch(
                branch.map((r, i) => (i === andIdx ? { param, op: 'eq', value: defaultVal } : r)),
              );
            }}
          >
            {paramChoices.map(p => (
              <option key={p.param} value={p.param}>{metadataLabel(p, 'label', p.label)}</option>
            ))}
          </select>

          <select
            aria-label={__("Location operator")}
            className={CONTROL}
            value={rule.op}
            disabled={disabled || domain === 'options_page'}
            onChange={e =>
              onUpdateBranch(
                branch.map((r, i) => (i === andIdx ? { ...r, op: e.target.value as LocationOp } : r)),
              )
            }
          >
            <option value="eq">{__("is equal to")}</option>
            {domain !== 'options_page' && <option value="neq">{__("is not equal to")}</option>}
          </select>

          {renderValueControl(rule, andIdx)}

          <div className="flex items-start gap-1">
            <AdminButton
              type="button"
              variant="secondary"
              size="sm"
              disabled={disabled || branch.length >= 16}
              onClick={() => onUpdateBranch([...branch, defaultRuleForDomain(domain)])}
            >
              {__("+ AND")}
            </AdminButton>
            {branch.length > 1 && (
              <AdminButton
                type="button"
                variant="danger"
                size="sm"
                disabled={disabled}
                aria-label={__("Remove rule")}
                onClick={() => onUpdateBranch(branch.filter((_, i) => i !== andIdx))}
                className="w-8 px-0"
              >
                ×
              </AdminButton>
            )}
          </div>
        </div>
      ))}
    </div>
  );
};

export const LocationRulesBuilder: React.FC<LocationRulesBuilderProps> = ({
  location,
  disabled = false,
  catalog,
  onRetryCatalog,
  onChange,
  onApiError,
}) => {
  useI18n();
  const domain = inferDomainFromLocation(location);
  const branchUids = useRowUids(location);
  const [localCatalog, setLocalCatalog] = useState<FieldTargetCatalog>({
    contentTypes: [],
    taxonomies: [],
    layouts: null,
    themeIds: [],
    optionsPages: [],
    loadError: '',
  });
  const [retry, setRetry] = useState(0);

  useEffect(() => {
    if (catalog) return;
    let alive = true;
    void loadFieldTargetCatalog(onApiError).then(loaded => {
      if (alive) setLocalCatalog(loaded);
    });
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [catalog, retry]);

  const effectiveCatalog = catalog ?? localCatalog;

  const switchDomain = (nextDomain: FieldGroupDomain) => {
    if (nextDomain === domain) return;
    onChange([[defaultRuleForDomain(nextDomain)]]);
  };

  const updateBranch = (orIdx: number, nextBranch: LocationRule[]) => {
    const next = location
      .map((branch, idx) => (idx === orIdx ? nextBranch : branch))
      .filter(branch => branch.length > 0);
    if (next.length === 0) return;
    onChange(next);
  };

  const paramChoices = allowedParamsForDomain(domain);

  return (
    <AdminSubPanel as="fieldset" className="space-y-3" data-testid="location-rules-builder">
      <legend className="sr-only">
        {__("Location rules")}
      </legend>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <p className="text-xs font-semibold uppercase tracking-wide text-zinc-700" aria-hidden="true">
            {__("Location rules")}
          </p>
          <AdminBadge tone="neutral">{enumLabel(domain)}</AdminBadge>
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {([
            ['content', __("Content")],
            ['term', __("Taxonomy Term")],
            ['options_page', __("Options Page")],
          ] as const).map(([dom, label]) => (
            <AdminButton
              key={dom}
              type="button"
              size="sm"
              variant={domain === dom ? 'primary' : 'secondary'}
              disabled={disabled}
              aria-pressed={domain === dom}
              onClick={() => switchDomain(dom)}
            >
              {label}
            </AdminButton>
          ))}
        </div>
      </div>

      <p className="text-xs text-zinc-500">
        {__("Every rule within a group uses AND; multiple groups use OR. Rules inside a group cannot mix Content, Term, and Options Page targets.")}
      </p>

      {effectiveCatalog.loadError && (
        <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2">
          <span>{effectiveCatalog.loadError}</span>
          <AdminButton
            type="button"
            variant="secondary"
            size="sm"
            disabled={disabled}
            onClick={() => {
              if (onRetryCatalog) onRetryCatalog();
              else setRetry(n => n + 1);
            }}
          >
            {__("Retry")}
          </AdminButton>
        </AdminAlert>
      )}
      <div className="space-y-2.5">
        {location.map((branch, orIdx) => (
          <LocationRuleBranch
            key={branchUids[orIdx]}
            branch={branch}
            orIdx={orIdx}
            totalBranches={location.length}
            domain={domain}
            paramChoices={paramChoices}
            disabled={disabled}
            catalog={effectiveCatalog}
            onUpdateBranch={nextBranch => updateBranch(orIdx, nextBranch)}
            onApiError={onApiError}
          />
        ))}
      </div>

      {location.length < 16 && (
        <AdminButton
          type="button"
          variant="secondary"
          size="sm"
          disabled={disabled}
          onClick={() => onChange([...location, [defaultRuleForDomain(domain)]])}
        >
          {__("+ Add rule group (OR)")}
        </AdminButton>
      )}
    </AdminSubPanel>
  );
};
