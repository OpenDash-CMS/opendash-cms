import { useEffect } from 'react';
import type { StudioTargetItem } from '../api/studio.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import { layoutPaths, routes, type Route } from './commerceLayout.ts';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import { studioTargetSourceBadge } from './StudioTargetList.tsx';
import type { StudioTemplateBuckets } from './studioTemplateGroups.ts';
import type { useCommerceLayout } from './useCommerceLayout.ts';

function transactionRouteLabel(route: Route): string {
  const map: Record<Route, string> = {
    cart: __('Cart'),
    checkout: __('Checkout'),
    account: __('Customer account'),
    'account-orders': __('Order history'),
    'order-lookup': __('Order lookup'),
    'order-received': __('Order confirmation'),
    'download-claim': __('Digital download claim'),
  };
  return map[route];
}

export function StudioTemplateGroupList({
  groupKey,
  buckets,
  previewLocale,
  commerceLayouts,
  canCreateLayout = false,
  onSelectTarget,
  onOpenCreateLayout,
}: {
  groupKey: string;
  buckets: StudioTemplateBuckets;
  previewLocale: string;
  commerceLayouts?: ReturnType<typeof useCommerceLayout> | null;
  canCreateLayout?: boolean;
  onSelectTarget: (targetKey: string) => void;
  onOpenCreateLayout?: () => void;
}) {
  const ensureLoaded = commerceLayouts?.ensureLoaded;
  useEffect(() => {
    if (groupKey === 'commerce-transactions') {
      ensureLoaded?.();
    }
  }, [ensureLoaded, groupKey]);

  if (groupKey === 'commerce-transactions') {
    const files = commerceLayouts?.source?.list.files ?? [];
    return (
      <div className="pb-6" data-testid="studio-panel-commerce-transactions">
        <p className="px-4 pt-3 pb-1 text-xs leading-relaxed text-zinc-500">
          {__('Customize storefront cart, checkout, and customer account page component structure.')}
        </p>
        <StudioGroupSection>
          {routes.map(route => {
            const { effective } = files.length > 0
              ? layoutPaths(route, previewLocale, files)
              : { effective: undefined };
            return (
              <StudioFlatMenuRow
                key={route}
                title={transactionRouteLabel(route)}
                badge={files.length > 0 ? (effective ? __('Theme') : __('Core default')) : undefined}
                tooltip={effective ?? `commerce/${route}`}
                testId={`studio-commerce-route-${route}`}
                onClick={() => commerceLayouts?.openRoute(route)}
              />
            );
          })}
        </StudioGroupSection>
      </div>
    );
  }

  const renderTargetRows = (items: readonly StudioTargetItem[]) => {
    if (items.length === 0) {
      return (
        <p className="px-4 py-4 text-xs text-zinc-500">
          {__('No templates in this section.')}
        </p>
      );
    }
    return (
      <StudioGroupSection>
        {items.map(item => {
          const badge = studioTargetSourceBadge(item);
          return (
            <StudioFlatMenuRow
              key={item.canonical_target_key}
              title={item.part_editor?.label ?? item.label}
              badge={metadataLabel(badge, 'label', badge.label)}
              tooltip={item.canonical_target_key}
              testId={`studio-target-${item.canonical_target_key}`}
              onClick={() => onSelectTarget(item.canonical_target_key)}
            />
          );
        })}
      </StudioGroupSection>
    );
  };

  if (groupKey === 'cpts') {
    return (
      <div className="pb-6" data-testid="studio-panel-templates-cpts">
        {buckets.cptGroups.length === 0 ? (
          <p className="px-4 py-4 text-xs text-zinc-500">{__('No custom post type templates.')}</p>
        ) : (
          buckets.cptGroups.map(cpt => (
            <StudioGroupSection key={cpt.key} label={metadataLabel(cpt, 'label', cpt.label)}>
              {cpt.targets.map(item => {
                const badge = studioTargetSourceBadge(item);
                return (
                  <StudioFlatMenuRow
                    key={item.canonical_target_key}
                    title={item.part_editor?.label ?? item.label}
                    badge={metadataLabel(badge, 'label', badge.label)}
                    tooltip={item.canonical_target_key}
                    testId={`studio-target-${item.canonical_target_key}`}
                    onClick={() => onSelectTarget(item.canonical_target_key)}
                  />
                );
              })}
            </StudioGroupSection>
          ))
        )}
      </div>
    );
  }

  let items: readonly StudioTargetItem[] = [];
  if (groupKey === 'header-footer') items = buckets.headerFooter;
  else if (groupKey === 'pages') items = buckets.pages;
  else if (groupKey === 'blog') items = buckets.blog;
  else if (groupKey === 'core') items = buckets.core;
  else if (groupKey === 'commerce-templates') items = buckets.commerce;
  else if (groupKey.startsWith('cpt:')) {
    const matched = buckets.cptGroups.find(cpt => cpt.key === groupKey || cpt.typeKey === groupKey.slice(4));
    items = matched?.targets ?? [];
  }

  return (
    <div className="pb-6" data-testid={`studio-panel-group-${groupKey}`}>
      {groupKey === 'pages' && canCreateLayout && onOpenCreateLayout ? (
        <div className="flex items-center justify-end px-4 pt-3 pb-2">
          <AdminButton
            size="sm"
            onClick={onOpenCreateLayout}
            data-testid="studio-create-page-layout-btn"
          >
            {__('+ New page layout')}
          </AdminButton>
        </div>
      ) : null}
      {renderTargetRows(items)}
    </div>
  );
}
