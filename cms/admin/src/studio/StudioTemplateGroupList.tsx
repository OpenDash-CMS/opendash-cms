import type { StudioTargetItem } from '../api/studio.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import { studioTargetSourceBadge } from './StudioTargetList.tsx';
import {
  partitionPagesGroup,
  partitionSharedPartsGroup,
  type StudioTemplateBuckets,
} from './studioTemplateGroups.ts';

export function StudioTemplateGroupList({
  groupKey,
  buckets,
  canCreateLayout = false,
  onSelectTarget,
  onOpenCreateLayout,
}: {
  groupKey: string;
  buckets: StudioTemplateBuckets;
  canCreateLayout?: boolean;
  onSelectTarget: (targetKey: string) => void;
  onOpenCreateLayout?: () => void;
}) {
  const renderTargetRows = (items: readonly StudioTargetItem[], label?: string) => {
    if (items.length === 0) {
      return (
        <p className="px-4 py-4 text-xs text-zinc-500">
          {__('No templates in this section.')}
        </p>
      );
    }
    return (
      <StudioGroupSection label={label}>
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

  if (groupKey === 'parts') {
    const { primary, advanced } = partitionSharedPartsGroup(buckets.sharedParts);
    return (
      <div className="pb-6" data-testid="studio-panel-group-parts">
        {buckets.sharedParts.length === 0 ? (
          renderTargetRows([])
        ) : (
          <>
            {primary.length > 0 ? renderTargetRows(primary) : null}
            {advanced.length > 0 ? renderTargetRows(advanced, __('Advanced parts')) : null}
          </>
        )}
      </div>
    );
  }

  if (groupKey === 'pages') {
    const { layouts, systemPages } = partitionPagesGroup(buckets.pages);
    return (
      <div className="pb-6" data-testid="studio-panel-group-pages">
        {canCreateLayout && onOpenCreateLayout ? (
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
        {buckets.pages.length === 0 ? (
          renderTargetRows([])
        ) : (
          <>
            {layouts.length > 0 ? renderTargetRows(layouts, __('Page templates & layouts')) : null}
            {systemPages.length > 0 ? renderTargetRows(systemPages, __('System pages')) : null}
          </>
        )}
      </div>
    );
  }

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
      {renderTargetRows(items)}
    </div>
  );
}
