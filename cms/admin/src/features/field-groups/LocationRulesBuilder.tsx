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
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, useI18n } from '../../i18n/index.tsx';
import { LocationChoicePicker, LocationRecordPicker } from './LocationValuePicker.tsx';
import { inferDomainFromLocation } from './fieldBuilderHelpers.ts';
const CONTROL =
  'h-8 w-full min-w-0 rounded-md border border-zinc-300 bg-white px-2 text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent';

interface LocationRulesBuilderProps {
  location: LocationRuleGroups;
  disabled?: boolean;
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

export const LocationRulesBuilder: React.FC<LocationRulesBuilderProps> = ({
  location,
  disabled = false,
  onChange,
  onApiError,
}) => {
  useI18n();
  const domain = inferDomainFromLocation(location);
  const [contentTypes, setContentTypes] = useState<OwnedContentTypeWithSettings[]>([]);
  const [taxonomies, setTaxonomies] = useState<TaxonomyDefinition[]>([]);
  const [layouts, setLayouts] = useState<ThemeLayoutCatalog | null>(null);
  const [themeIds, setThemeIds] = useState<string[]>([]);
  const [loadError, setLoadError] = useState('');
  const [retry, setRetry] = useState(0);
  const [optionsPages, setOptionsPages] = useState<CustomOptionsPageDefinition[]>([]);

  useEffect(() => {
    let alive = true;
    setLoadError('');
    const failed = (cause: unknown) => {
      if (!alive) return;
      const fallback = __("Could not load rule targets.");
      setLoadError(fallback);
      onApiError?.(cause, fallback);
    };
    void Promise.all([
      listContentTypes().catch(cause => { failed(cause); return []; }),
      listTaxonomyDefinitions().catch(cause => { failed(cause); return []; }),
      getActiveThemeLayouts().catch(cause => { failed(cause); return null; }),
      getThemes().catch(cause => { failed(cause); return null; }),
      listOptionsPages().catch(cause => { failed(cause); return []; }),
    ]).then(([cts, taxes, themeLayoutSnap, themesSnap, optPages]) => {
      if (!alive) return;
      setContentTypes(cts.filter(ct => ct.descriptor.key !== 'pattern' && ct.descriptor.key !== 'section'));
      setTaxonomies(taxes);
      setLayouts(themeLayoutSnap);
      setOptionsPages(optPages);
      if (themesSnap) {
        const uniq = Array.from(new Set(themesSnap.revisions.map(r => r.theme_id)));
        setThemeIds(uniq);
      }
    });
    return () => { alive = false; };
  }, [retry]);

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

  const renderValueControl = (rule: LocationRule, orIdx: number, andIdx: number) => {
    const setValue = (val: string) =>
      updateBranch(orIdx, location[orIdx].map((r, i) => (i === andIdx ? { ...r, value: val } : r)));

    switch (rule.param) {
      case 'content_type':
        return <LocationChoicePicker value={rule.value} disabled={disabled} onChange={setValue} choices={[
          ...(rule.op === 'eq' ? [{ value: 'all', label: __("All content types (all)") }] : []),
          ...contentTypes.map(ct => ({ value: ct.descriptor.key, label: `${ct.descriptor.label} (${ct.descriptor.key})` })),
        ]} />;
      case 'taxonomy_term':
        return <LocationChoicePicker value={rule.value} disabled={disabled} onChange={setValue} choices={[
          ...(rule.op === 'eq' ? [{ value: 'all', label: __("All taxonomies (all)") }] : []),
          ...taxonomies.map(tax => ({ value: tax.key, label: `${tax.label} (${tax.key})` })),
        ]} />;
      case 'special_page':
        return (
          <select aria-label={__("Rule value")} className={CONTROL} value={rule.value} disabled={disabled}
            onChange={e => setValue(e.target.value)}>
            <option value="homepage">{__("Homepage (homepage)")}</option>
            <option value="posts_page">{__("Posts Page (posts_page)")}</option>
          </select>
        );
      case 'user_role':
        return (
          <select aria-label={__("Rule value")} className={CONTROL} value={rule.value} disabled={disabled}
            onChange={e => setValue(e.target.value)}>
            <option value="admin">{__("Administrator (admin)")}</option>
            <option value="editor">{__("Editor (editor)")}</option>
          </select>
        );
      case 'page_layout':
        return <LocationChoicePicker value={rule.value} disabled={disabled} onChange={setValue}
          choices={(layouts?.page_layouts ?? []).map(item => ({ value: item.key, label: item.key }))} />;
      case 'custom_template':
        return <LocationChoicePicker value={rule.value} disabled={disabled} onChange={setValue}
          choices={(layouts?.custom_templates ?? []).map(item => ({ value: item.custom_key, label: item.custom_key }))} />;
      case 'options_page':
        return <LocationChoicePicker value={rule.value} disabled={disabled} onChange={setValue} choices={[
          { value: 'site_global', label: __("Site settings") },
          ...themeIds.map(id => ({ value: `theme:${id}`, label: `theme:${id}` })),
          ...optionsPages.map(page => ({ value: `custom:${page.page_key}`, label: `${page.title} (${page.page_key})` })),
        ]} />;
      case 'entry_taxonomy':
      case 'entry_id':
        return <LocationRecordPicker kind={rule.param} value={rule.value} disabled={disabled} contentTypes={contentTypes}
          taxonomies={taxonomies} onChange={setValue} onApiError={onApiError} />;
    }
  };

  const paramChoices = allowedParamsForDomain(domain);

  return (
    <fieldset className="space-y-3 rounded-xl border border-zinc-200 bg-zinc-50/40 p-4" data-testid="location-rules-builder">
      <legend className="sr-only">
        {__("Location rules")}
      </legend>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <p className="text-xs font-semibold uppercase tracking-wide text-zinc-700" aria-hidden="true">
            {__("Location rules")}
          </p>
          <AdminBadge tone="neutral">{domain}</AdminBadge>
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {([
            ['content', __("Content")],
            ['term', __("Taxonomy Term")],
            ['options_page', __("Options Page")],
          ] as const).map(([dom, label]) => (
            <button
              key={dom}
              type="button"
              disabled={disabled}
              aria-pressed={domain === dom}
              onClick={() => switchDomain(dom)}
              className={
                'h-8 rounded-md px-3 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent ' +
                (domain === dom ? 'bg-od-accent text-white' : 'border border-zinc-300 bg-white text-zinc-700 hover:border-zinc-400 hover:bg-zinc-50')
              }
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <p className="text-xs text-zinc-500">
        {__("Every rule within a group uses AND; multiple groups use OR. Rules inside a group cannot mix Content, Term, and Options Page targets.")}
      </p>

      {loadError && (
        <AdminAlert tone="error" className="flex flex-wrap items-center justify-between gap-2">
          <span>{loadError}</span>
          <AdminButton type="button" variant="secondary" size="sm" disabled={disabled} onClick={() => setRetry(n => n + 1)}>
            {__("Retry")}
          </AdminButton>
        </AdminAlert>
      )}
      <div className="space-y-2.5">
        {location.map((branch, orIdx) => (
          <div key={orIdx} className="space-y-2 rounded-lg border border-zinc-200 bg-white p-3">
            <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
              <span>{orIdx === 0 ? __("Show this field group if") : __("OR")}</span>
              {location.length > 1 && (
                <button type="button" disabled={disabled}
                  onClick={() => updateBranch(orIdx, [])}
                  className="rounded text-rose-600 hover:underline focus-visible:outline-2 focus-visible:outline-od-accent">
                  {__("Remove OR group")}
                </button>
              )}
            </div>

            {branch.map((rule, andIdx) => (
              <div key={andIdx} className="grid grid-cols-1 items-start gap-2 sm:grid-cols-[minmax(0,170px)_minmax(0,130px)_minmax(0,1fr)_auto]">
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
                    updateBranch(
                      orIdx,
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
                    updateBranch(
                      orIdx,
                      branch.map((r, i) => (i === andIdx ? { ...r, op: e.target.value as LocationOp } : r)),
                    )
                  }
                >
                  <option value="eq">{__("is equal to")}</option>
                  {domain !== 'options_page' && <option value="neq">{__("is not equal to")}</option>}
                </select>

                {renderValueControl(rule, orIdx, andIdx)}

                <div className="flex items-start gap-1">
                  <button
                    type="button"
                    disabled={disabled || branch.length >= 16}
                    onClick={() => updateBranch(orIdx, [...branch, defaultRuleForDomain(domain)])}
                    className="h-8 rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40"
                  >
                    {__("+ AND")}
                  </button>
                  {branch.length > 1 && (
                    <button
                      type="button"
                      disabled={disabled}
                      onClick={() => updateBranch(orIdx, branch.filter((_, i) => i !== andIdx))}
                      className="inline-flex h-8 w-8 items-center justify-center rounded-md border border-rose-200 bg-rose-50 text-xs font-medium text-rose-700 hover:border-rose-300 hover:bg-rose-100 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40"
                    >
                      ×
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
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
    </fieldset>
  );
};
