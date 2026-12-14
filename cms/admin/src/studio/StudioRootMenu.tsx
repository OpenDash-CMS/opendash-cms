import { __ } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import type { OptionsPageMenuItem } from '../shell/AdminShellMenu.tsx';
import { StudioFlatMenuRow, StudioGroupSection } from './StudioFlatMenuList.tsx';
import type { StudioTemplateBuckets } from './studioTemplateGroups.ts';

export interface StudioRootMenuProps {
  commerceEnabled: boolean;
  dirtyFlags: {
    identity: boolean;
    contactSocial: boolean;
    styles: boolean;
    themeOptions: boolean;
    menus: boolean;
    reading: boolean;
    templates?: boolean;
    commerceStyles: boolean;
    customPageKeys: ReadonlySet<string>;
  };
  styleSwatches: string[];
  commerceSwatches: string[];
  hasThemeOptions: boolean;
  customAppearancePages: OptionsPageMenuItem[];
  templateBuckets: StudioTemplateBuckets;
  onNavigateHash: (hash: string) => void;
}

export function StudioRootMenu({
  commerceEnabled,
  dirtyFlags,
  styleSwatches,
  commerceSwatches,
  hasThemeOptions,
  customAppearancePages,
  templateBuckets,
  onNavigateHash,
}: StudioRootMenuProps) {
  return (
    <div className="pb-6" data-testid="studio-root-menu">
      <StudioGroupSection label={__('GENERAL')}>
        <StudioFlatMenuRow
          title={__('Site identity')}
          dirty={dirtyFlags.identity}
          testId="studio-nav-identity"
          onClick={() => onNavigateHash('#/studio/identity')}
        />
        <StudioFlatMenuRow
          title={__('Contact & social')}
          dirty={dirtyFlags.contactSocial}
          testId="studio-nav-contact-social"
          onClick={() => onNavigateHash('#/studio/contact-social')}
        />
        <StudioFlatMenuRow
          title={__('Homepage & reading')}
          dirty={dirtyFlags.reading}
          testId="studio-nav-reading"
          onClick={() => onNavigateHash('#/studio/reading')}
        />
        {customAppearancePages.map(page => (
          <StudioFlatMenuRow
            key={page.page_key}
            title={page.menu_label}
            dirty={dirtyFlags.customPageKeys.has(page.page_key)}
            testId={`studio-nav-custom-${page.page_key}`}
            onClick={() => onNavigateHash(`#/studio/options/custom/${encodeURIComponent(page.page_key)}`)}
          />
        ))}
      </StudioGroupSection>

      <StudioGroupSection label={__('DESIGN & NAVIGATION')}>
        <StudioFlatMenuRow
          title={__('Colors & styles')}
          swatches={styleSwatches}
          dirty={dirtyFlags.styles}
          testId="studio-nav-styles"
          onClick={() => onNavigateHash('#/studio/styles')}
        />
        {hasThemeOptions ? (
          <StudioFlatMenuRow
            title={__('Theme options')}
            dirty={dirtyFlags.themeOptions}
            testId="studio-nav-theme-options"
            onClick={() => onNavigateHash('#/studio/options/theme')}
          />
        ) : null}
        <StudioFlatMenuRow
          title={__('Menus')}
          dirty={dirtyFlags.menus}
          testId="studio-nav-menus"
          onClick={() => onNavigateHash('#/studio/menus')}
        />
      </StudioGroupSection>

      <StudioGroupSection label={__('LAYOUT & TEMPLATES')}>
        <StudioFlatMenuRow
          title={__('Header & footer')}
          badge={String(templateBuckets.headerFooter.length)}
          testId="studio-nav-group-header-footer"
          onClick={() => onNavigateHash('#/studio/templates-group/header-footer')}
        />
        <StudioFlatMenuRow
          title={__('Pages')}
          badge={String(templateBuckets.pages.length)}
          testId="studio-nav-group-pages"
          onClick={() => onNavigateHash('#/studio/templates-group/pages')}
        />
        <StudioFlatMenuRow
          title={__('Blog')}
          badge={String(templateBuckets.blog.length)}
          testId="studio-nav-group-blog"
          onClick={() => onNavigateHash('#/studio/templates-group/blog')}
        />
        {templateBuckets.collapseCptRoot ? (
          <StudioFlatMenuRow
            title={__('Custom post types')}
            badge={String(templateBuckets.cptGroups.length)}
            testId="studio-nav-group-cpts"
            onClick={() => onNavigateHash('#/studio/templates-group/cpts')}
          />
        ) : (
          templateBuckets.cptGroups.map(cpt => (
            <StudioFlatMenuRow
              key={cpt.key}
              title={metadataLabel(cpt, 'label', cpt.label)}
              badge={String(cpt.targets.length)}
              testId={`studio-nav-group-${cpt.typeKey}`}
              onClick={() => onNavigateHash(`#/studio/templates-group/${encodeURIComponent(cpt.key)}`)}
            />
          ))
        )}
        <StudioFlatMenuRow
          title={__('Core templates')}
          badge={String(templateBuckets.core.length)}
          testId="studio-nav-group-core"
          onClick={() => onNavigateHash('#/studio/templates-group/core')}
        />
        <StudioFlatMenuRow
          title={__('All templates & parts')}
          dirty={Boolean(dirtyFlags.templates)}
          testId="studio-nav-templates"
          onClick={() => onNavigateHash('#/studio/templates')}
        />
      </StudioGroupSection>

      {commerceEnabled ? (
        <StudioGroupSection label={__('ECOMMERCE')}>
          <StudioFlatMenuRow
            title={__('Store styles')}
            swatches={commerceSwatches}
            dirty={dirtyFlags.commerceStyles}
            testId="studio-nav-commerce-styles"
            onClick={() => onNavigateHash('#/studio/commerce/styles')}
          />
          <StudioFlatMenuRow
            title={__('Product & catalog')}
            badge={String(templateBuckets.commerce.length)}
            testId="studio-nav-commerce-templates"
            onClick={() => onNavigateHash('#/studio/commerce/templates')}
          />
          <StudioFlatMenuRow
            title={__('Cart, Checkout & Account')}
            badge="7"
            testId="studio-nav-commerce-transactions"
            onClick={() => onNavigateHash('#/studio/commerce/transactions')}
          />
        </StudioGroupSection>
      ) : null}
    </div>
  );
}
