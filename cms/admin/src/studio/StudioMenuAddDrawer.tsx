import type { FormEvent } from 'react';
import { metadataLabel } from '../i18n/metadata.ts';
import { __, _x, useI18n } from '../i18n/index.tsx';
import type { MenuTargetKind } from '../api/menus.ts';
import type { CommercePermalinksSnapshot } from '../api/settings.ts';
import type { TaxonomyTerm } from '../api/taxonomy.ts';

export type MenuAddTab = MenuTargetKind | 'store';

export interface EntrySearchOption {
  id: number;
  title: string;
  content_type_key: string;
  localized_metadata?: Record<string, Record<string, string>>;
}

interface Props {
  commerceEnabled: boolean;
  previewLocale?: string;
  defaultLocale?: string;
  addTab: MenuAddTab;
  onChangeTab: (tab: MenuAddTab) => void;
  addEntryId: number | null;
  onChangeEntryId: (id: number | null) => void;
  entrySearch: string;
  onChangeEntrySearch: (q: string) => void;
  entryLoading: boolean;
  entryError: boolean;
  entries: EntrySearchOption[];
  addTermId: number | null;
  onChangeTermId: (id: number | null) => void;
  terms: TaxonomyTerm[];
  taxonomyDefinitionLabel: (kind: string) => string | undefined;
  refsLoading: boolean;
  addExternalUrl: string;
  onChangeExternalUrl: (url: string) => void;
  addLabel: string;
  onChangeAddLabel: (label: string) => void;
  storePermalinks: CommercePermalinksSnapshot | null;
  storePermalinksLoading: boolean;
  storePermalinksError: string | null;
  onRetryStorePermalinks: () => void;
  onQuickAddStoreLink: (defaultLabel: string, resolvedUrl: string) => void;
  onSubmit: (event: FormEvent) => void;
  inputClassName: string;
}

function resolveStorePresetUrl(
  slug: string,
  resolvedDefaultUrl: string,
  previewLocale?: string,
  defaultLocale?: string,
): string {
  const loc = previewLocale?.trim() ?? '';
  const defLoc = defaultLocale?.trim() ?? '';
  if (loc && defLoc && loc !== defLoc) {
    const cleanSlug = slug.replace(/^\/+|\/+$/g, '');
    return cleanSlug ? `/${loc}/${cleanSlug}` : `/${loc}`;
  }
  return resolvedDefaultUrl;
}

export function StudioMenuAddDrawer({
  commerceEnabled,
  previewLocale,
  defaultLocale,
  addTab,
  onChangeTab,
  addEntryId,
  onChangeEntryId,
  entrySearch,
  onChangeEntrySearch,
  entryLoading,
  entryError,
  entries,
  addTermId,
  onChangeTermId,
  terms,
  taxonomyDefinitionLabel,
  refsLoading,
  addExternalUrl,
  onChangeExternalUrl,
  addLabel,
  onChangeAddLabel,
  storePermalinks,
  storePermalinksLoading,
  storePermalinksError,
  onRetryStorePermalinks,
  onQuickAddStoreLink,
  onSubmit,
  inputClassName,
}: Props) {
  useI18n();
  const tabs: ReadonlyArray<readonly [MenuAddTab, string]> = commerceEnabled
    ? [
        ['entry', _x("Page / post", "studio.page_post_203")],
        ['term', _x("Taxonomy term", "studio.taxonomy_term")],
        ['store', __("Store")],
        ['external', 'URL'],
      ]
    : [
        ['entry', _x("Page / post", "studio.page_post_203")],
        ['term', _x("Taxonomy term", "studio.taxonomy_term")],
        ['external', 'URL'],
      ];

  const storePresets = storePermalinks
    ? [
        {
          key: 'shop',
          label: __("Shop"),
          url: resolveStorePresetUrl(
            storePermalinks.slugs.shop,
            storePermalinks.resolved_urls.shop,
            previewLocale,
            defaultLocale,
          ),
        },
        {
          key: 'cart',
          label: __("Cart"),
          url: resolveStorePresetUrl(
            storePermalinks.slugs.cart,
            storePermalinks.resolved_urls.cart,
            previewLocale,
            defaultLocale,
          ),
        },
        {
          key: 'checkout',
          label: __("Checkout"),
          url: resolveStorePresetUrl(
            storePermalinks.slugs.checkout,
            storePermalinks.resolved_urls.checkout,
            previewLocale,
            defaultLocale,
          ),
        },
        {
          key: 'account',
          label: __("My Account"),
          url: resolveStorePresetUrl(
            storePermalinks.slugs.account,
            storePermalinks.resolved_urls.account,
            previewLocale,
            defaultLocale,
          ),
        },
        {
          key: 'orders_lookup',
          label: __("Order Lookup"),
          url: resolveStorePresetUrl(
            storePermalinks.slugs.orders_lookup,
            storePermalinks.resolved_urls.orders_lookup,
            previewLocale,
            defaultLocale,
          ),
        },
      ]
    : [];

  return (
    <form
      onSubmit={onSubmit}
      data-testid="studio-menu-add-drawer"
      className="space-y-2 rounded-lg border border-sky-200 bg-sky-50/40 p-2.5"
    >
      <div className={`grid gap-1 rounded bg-white p-0.5 border border-zinc-200 ${commerceEnabled ? 'grid-cols-4' : 'grid-cols-3'}`}>
        {tabs.map(([kind, text]) => (
          <button
            key={kind}
            type="button"
            data-testid={`studio-menu-add-tab-${kind}`}
            onClick={() => onChangeTab(kind)}
            className={'rounded py-1 text-[11px] font-medium transition-colors ' +
              (addTab === kind
                ? 'bg-sky-600 text-white'
                : 'text-zinc-600 hover:bg-zinc-100')}
          >
            {text}
          </button>
        ))}
      </div>

      {addTab === 'entry' && (
        <div className="space-y-1.5">
          <input
            type="search"
            aria-label={__('Search menu content')}
            value={entrySearch}
            onChange={event => onChangeEntrySearch(event.target.value)}
            placeholder={__('Search published content…')}
            className={inputClassName}
          />
          {entryError && <p role="alert">{__('Could not search content.')}</p>}
          <select
            aria-label={__("Select a page or post")}
            className={inputClassName}
            value={addEntryId ?? ''}
            disabled={refsLoading}
            onChange={e => onChangeEntryId(e.target.value ? Number(e.target.value) : null)}
          >
            <option value="">{entryLoading ? __("Loading…") : __("Select content…")}</option>
            {entries.length === 0 && <option value="">{refsLoading ? __("Loading…") : __("(No published entries)")}</option>}
            {entries.map(entry => (
              <option key={entry.id} value={entry.id}>
                {metadataLabel(entry, 'title', entry.title)} ({entry.content_type_key})
              </option>
            ))}
          </select>
        </div>
      )}

      {addTab === 'term' && (
        <select
          aria-label={__("Select taxonomy term")}
          className={inputClassName}
          value={addTermId ?? ''}
          disabled={refsLoading}
          onChange={e => onChangeTermId(e.target.value ? Number(e.target.value) : null)}
        >
          {terms.length === 0 && <option value="">{refsLoading ? __("Loading…") : __("(No taxonomy terms)")}</option>}
          {terms.map(term => (
            <option key={term.id} value={term.id}>
              {metadataLabel(term, 'name', term.name)} ({taxonomyDefinitionLabel(term.kind) ?? term.kind})
            </option>
          ))}
        </select>
      )}

      {addTab === 'store' && commerceEnabled && (
        <div className="space-y-1.5" data-testid="studio-menu-store-quick-add">
          {storePermalinksLoading && (
            <p className="text-[11px] text-zinc-500" role="status">{__("Loading storefront links…")}</p>
          )}
          {!storePermalinksLoading && storePermalinksError && (
            <div className="space-y-1.5 rounded border border-rose-200 bg-rose-50 px-2 py-1.5 text-[11px] text-rose-800" role="alert">
              <p>{storePermalinksError}</p>
              <button
                type="button"
                onClick={onRetryStorePermalinks}
                className="rounded border border-rose-300 bg-white px-2 py-0.5 font-medium text-rose-900 hover:bg-rose-100"
              >
                {__("Retry")}
              </button>
            </div>
          )}
          {!storePermalinksLoading && !storePermalinksError && storePermalinks && (
            <div className="space-y-1">
              {storePresets.map(({ key, label: presetLabel, url }) => (
                <button
                  key={key}
                  type="button"
                  data-testid={`studio-menu-store-preset-${key}`}
                  onClick={() => onQuickAddStoreLink(presetLabel, url)}
                  className="flex w-full items-center justify-between gap-2 rounded border border-zinc-200 bg-white px-2.5 py-1.5 text-left text-xs text-zinc-900 hover:border-sky-300 hover:bg-sky-50"
                >
                  <span className="font-medium">{presetLabel}</span>
                  <span className="truncate font-mono text-[11px] text-zinc-500">{url}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {addTab === 'external' && (
        <input
          type="text"
          placeholder={__("https://... or /contact")}
          aria-label={_x("URL", "studio.url")}
          className={inputClassName}
          value={addExternalUrl}
          onChange={e => onChangeExternalUrl(e.target.value)}
        />
      )}

      <input
        type="text"
        placeholder={__("Display label (leave blank to use the title)")}
        aria-label={__("Display label")}
        className={inputClassName}
        value={addLabel}
        onChange={e => onChangeAddLabel(e.target.value)}
      />

      {addTab !== 'store' && (
        <button
          type="submit"
          className="w-full rounded-md bg-sky-600 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
        >
          {__("Add to menu")}
        </button>
      )}
    </form>
  );
}
