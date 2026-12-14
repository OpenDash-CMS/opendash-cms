import { AdminButton, ADMIN_CONTROL_CLASS } from '../../components/AdminPrimitives.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';
import type { SeoWorkspace } from "./seoDraft.ts";
import { BodyTabs } from './BodyTabs.tsx';
import { MixedBodyEditor } from './MixedBodyEditor.tsx';
import { EntrySeoPanel } from './EntrySeoPanel.tsx';
import { __, _x, useI18n } from '../../i18n/index.tsx';
import React, { useState } from 'react';
import type {
  ContentFieldValue,
  EffectiveEditorConfigProjection,
  EffectivePanelProjection,
} from '../content/types.ts';
import { PanelFieldSliceForm } from './PanelFieldSliceForm.tsx';
import { PluginMetaboxPanel } from './PluginMetaboxPanel.tsx';
import type { MetaboxBridgeRegistry } from './metaboxHelpers.ts';
import { PublishBoxPanel } from './PublishBoxPanel.tsx';
import { TermPicker } from '../taxonomy/TermPicker.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';

export interface PanelRegionRendererProps {
  config: EffectiveEditorConfigProjection;
  values: Record<string, ContentFieldValue>;
  clearedFields: string[];
  title: string;
  slug: string;
  publicationStatus: 'draft' | 'published';
  customPath: string;
  seoCanonical?: string; seoTitle: string; seoDescription: string; seoOgImageId: string; seoNoindex: boolean; seoWorkspace?: SeoWorkspace;
  collapsedPanels: Record<string, boolean>; fieldErrors: Record<string, string>;
  actionOutputs: Record<string, string>; actionBusy: Record<string, boolean>;
  entryId: number | null; draftKey?: string; bodySite: string; bodyVersion: number | null;
  userId: number | null; userRole?: 'admin' | 'editor';
  termIds: number[]; primaryCategoryTermId: number | null;
  publicPath: string | null; draftPreviewPath?: string | null;
  isPublic?: boolean; publicationPolicy?: 'immediate' | 'draft_publish';
  createdAt?: string | null; updatedAt?: string | null;
  onCreatedAtChange?: (isoUtc: string | null) => void; onUpdatedAtChange?: (isoUtc: string | null) => void;
  revisionsControlNode?: React.ReactNode; templatePanelNode?: React.ReactNode; locale?: string | null; translationPanelNode?: React.ReactNode;
  isHierarchical?: boolean; supportsMenuOrder?: boolean; parentId?: number | null; menuOrder?: number;
  parentOptions?: Array<{ id: number; title: string; parent_id?: number | null }>;
  onParentIdChange?: (id: number | null) => void; onMenuOrderChange?: (order: number) => void;
  onToggleCollapse: (panelId: string) => void; onTitleChange: (title: string) => void; onSlugChange: (slug: string) => void;
  onPublicationStatusChange: (status: 'draft' | 'published') => void; onTermIdsChange: (ids: number[]) => void;
  onPrimaryCategoryChange: (id: number | null) => void; onApiError: (error: unknown, fallback: string) => void;
  onFieldChange: (key: string, value: ContentFieldValue) => void;
  onPickMedia: (fieldKey: string, kind: 'image' | 'gallery') => void; onFieldClear: (key: string) => void;
  onCustomPathChange: (path: string) => void;
  onSeoChange: (patch: { title?: string; description?: string; og_image_id?: string; canonical_url?: string; noindex?: boolean }) => void;
  onRunAction: (pluginId: string, actionId: string, panelId: string) => void;
  onSave: (intent?: 'draft' | 'published') => void; onDelete?: () => void;
  onOpenBuilder: () => void; canOpenBuilder: boolean; canDiscard?: boolean; hasStaleConflict?: boolean;
  onDiscardChanges?: () => void; persistedStatus?: 'draft' | 'published'; discardEpoch?: number;
  onSourceDirtyChange?: (dirty: boolean) => void; csrfToken: string | null; siteTimezone?: string; saving: boolean; dirty: boolean;
  metaboxRegistry?: MetaboxBridgeRegistry; metaboxValues?: Record<string, Record<string, unknown>>; metaboxErrors?: Record<string, string>;
  onMetaboxValuesChange?: (panelId: string, next: Record<string, unknown>) => void; onMetaboxDirty?: () => void;
  commercePanelNode?: React.ReactNode;
  commerceGalleryPanelNode?: React.ReactNode;
}

export const PanelRegionRenderer: React.FC<PanelRegionRendererProps> = ({
  config,
  values,
  clearedFields,
  title,
  slug,
  publicationStatus,
  customPath,
  seoCanonical = '', seoTitle,
  seoDescription,
  seoOgImageId,
  seoNoindex, seoWorkspace,
  collapsedPanels,
  fieldErrors,
  actionOutputs,
  actionBusy,
  entryId, draftKey, bodySite, bodyVersion,
  userId,
  userRole = 'editor',
  termIds,
  primaryCategoryTermId,
  publicPath,
  draftPreviewPath,
  isPublic = true,
  publicationPolicy,
  createdAt,
  updatedAt,
  onCreatedAtChange,
  onUpdatedAtChange,
  revisionsControlNode,
  templatePanelNode,
  locale,
  translationPanelNode,
  isHierarchical = false,
  supportsMenuOrder = false,
  parentId = null,
  menuOrder = 0,
  parentOptions = [],
  onParentIdChange,
  onMenuOrderChange,
  onToggleCollapse,
  onTitleChange,
  onSlugChange,
  onPublicationStatusChange,
  onTermIdsChange,
  onPrimaryCategoryChange,
  onApiError,
  onFieldChange,
  onPickMedia,
  onFieldClear,
  onCustomPathChange,
  onSeoChange,
  onRunAction,
  onSave,
  onDelete,
  onOpenBuilder,
  canOpenBuilder,
  canDiscard = false,
  hasStaleConflict = false,
  onDiscardChanges,
  persistedStatus = 'draft',
  discardEpoch = 0,
  onSourceDirtyChange,
  csrfToken,
  siteTimezone,
  saving,
  dirty,
  metaboxRegistry, metaboxValues = {}, metaboxErrors = {}, onMetaboxValuesChange, onMetaboxDirty,
  commercePanelNode, commerceGalleryPanelNode,
}) => {
  useI18n();
  const [editingPermalink, setEditingPermalink] = useState(false);
  const isBuiltInContent = config.type_key === 'post' || config.type_key === 'page';
  const isDraftPublish = publicationPolicy === 'draft_publish' || isBuiltInContent;
  const permalinkPreview = customPath.trim()
    ? (customPath.trim().startsWith('/') ? customPath.trim() : `/${customPath.trim()}`)
    : `/${slug || '...'}`;

  const renderPanelBody = (proj: EffectivePanelProjection) => {
    const labelPlacement = proj.panel.presentation?.label_placement ?? 'top';
    const renderSlice = (
      fieldKeys: readonly string[], usePanelFields = false,
      extra?: { bodyRichTextHideLabel?: boolean; bodyRichTextTrailingTab?: React.ReactNode },
    ) => (
      <PanelFieldSliceForm key={`${userId}:${config.type_key}:${entryId ?? 'new'}:${proj.panel.panel_id}`}
        config={config} proj={proj} fieldKeys={fieldKeys} usePanelFields={usePanelFields}
        labelPlacement={labelPlacement} values={values} clearedFields={clearedFields} fieldErrors={fieldErrors}
        csrfToken={csrfToken} locale={locale} siteTimezone={siteTimezone}
        onFieldChange={onFieldChange} onFieldClear={onFieldClear}
        bodyRichTextHideLabel={extra?.bodyRichTextHideLabel} bodyRichTextTrailingTab={extra?.bodyRichTextTrailingTab}
        onApiError={onApiError} />
    );
    const kind = proj.panel.kind;
    if (kind.kind === 'core_built_in') {
      switch (kind.core_key) {
        case 'title_slug': {
          const showSlugEditor = editingPermalink || Boolean(fieldErrors.slug);
          return (
            <div className="space-y-2.5">
              <div>
                <input
                  id="entry-title-input"
                  type="text"
                  aria-label={__("Title")}
                  placeholder={
                    config.type_key === 'post'
                      ? __('Enter post title...')
                      : config.type_key === 'page'
                        ? __('Enter page title...')
                        : __('Enter {{value1}} title...', { value1: metadataLabel(config, 'label', config.label).toLowerCase() })
                  }
                  className="h-11 w-full rounded-lg border border-zinc-300 bg-white px-3.5 text-base font-semibold text-zinc-950 placeholder:font-normal placeholder:text-zinc-400 focus-visible:outline-2 focus-visible:outline-od-accent"
                  value={title}
                  onChange={e => onTitleChange(e.target.value)}
                  required
                />
                {fieldErrors.title && <p className="mt-1 text-xs font-medium text-rose-700" role="alert">{metadataLabel(fieldErrors, 'title', fieldErrors.title)}</p>}
              </div>

              <div className="flex flex-wrap items-center gap-1.5 text-xs text-zinc-600">
                <span className="font-medium text-zinc-500">{__("Permalink:")}</span>
                {publicPath ? (
                  <a href={publicPath} target="_blank" rel="noopener noreferrer"
                    className="font-mono text-od-accent hover:underline">
                    {publicPath}
                  </a>
                ) : (
                  <code className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-zinc-700">
                    {permalinkPreview}
                  </code>
                )}
                <AdminButton
                  variant="secondary"
                  size="sm"
                  onClick={() => setEditingPermalink(prev => !prev)}
                  className="ml-1 h-6 px-2 text-[11px]"
                >
                  {showSlugEditor ? __('Close') : _x('Edit', 'shell.edit')}
                </AdminButton>
              </div>

              {showSlugEditor && (
                <div className="grid grid-cols-1 gap-3 rounded-lg border border-zinc-200 bg-zinc-50/70 p-3 sm:grid-cols-2">
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Slug *")}</span>
                    <input
                      id="entry-slug-input"
                      type="text"
                      className="h-8 w-full rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                      value={slug}
                      onChange={e => onSlugChange(e.target.value)}
                      required
                    />
                    {fieldErrors.slug && <span className="text-xs text-rose-700">{fieldErrors.slug}</span>}
                  </label>
                  <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700">
                    <span>{__("Custom path")}</span>
                    <input
                      type="text"
                      placeholder={__("/custom-path")}
                      className="h-8 w-full rounded-md border border-zinc-300 bg-white px-2.5 font-mono text-xs text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                      value={customPath}
                      onChange={e => onCustomPathChange(e.target.value)}
                    />
                  </label>
                </div>
              )}
            </div>
          );
        }
        case 'body_editor': {
          const rawBody = clearedFields.includes('body') ? '' : values.body;
          const bodyProps = {
            scopeKey: draftKey ?? `${config.type_key}:${entryId ?? 'new'}`,
            value: typeof rawBody === 'string' ? rawBody : '',
            disabled: saving || !config.effective_fields.body?.editable,
            csrfToken, onSourceDirtyChange, onOpenBuilder,
            onChange: (body: string) => onFieldChange('body', body),
          };
          if (isBuiltInContent && canOpenBuilder) return (
            <BodyTabs {...bodyProps} site={bodySite} user={userId ?? 0} version={bodyVersion}
              key={`${userId}:${draftKey}:${discardEpoch}`} />
          );
          const hasOdBlocks = typeof rawBody === 'string' && rawBody.includes('<!-- od:');
          const renderBuilderTab = (standalone: boolean) =>
            canOpenBuilder ? (
              <AdminButton
                variant="secondary"
                size="sm"
                data-testid="open-ux-builder-toolbar"
                onClick={onOpenBuilder}
                disabled={saving}
                className={`${standalone ? 'rounded-b-none rounded-t-md' : '-ml-px rounded-b-none rounded-tl-none rounded-tr-md'} border-b-0 bg-zinc-50 text-od-accent hover:bg-od-accent/10 hover:text-od-accent-hover`}
              >
                {__('Edit with Builder')}
              </AdminButton>
            ) : null;
          if (hasOdBlocks) {
            return (
              <div className="min-w-0">
                {canOpenBuilder && <div className="relative z-10 -mb-px flex justify-end">{renderBuilderTab(true)}</div>}
                <MixedBodyEditor {...bodyProps} key={`${userId}:${bodyProps.scopeKey}`}
                  discardEpoch={discardEpoch} canOpenBuilder={canOpenBuilder} />
              </div>
            );
          }
          return renderSlice(['body'], false, {
            bodyRichTextHideLabel: true,
            bodyRichTextTrailingTab: renderBuilderTab(false),
          });
        }
        case 'featured_image': {
          const eff = config.effective_fields.featured_image;
          if (!eff) return null;
          const isCleared = clearedFields.includes('featured_image');
          const imgId = isCleared ? '' : (typeof values.featured_image === 'string' ? values.featured_image.trim() : '');
          const canEditImg = eff.editable && eff.effective_status === 'active';
          const imgErr = fieldErrors.featured_image;
          return (
            <div className="space-y-2.5" data-field-key="featured_image">
              {imgId ? (
                <>
                  <AdminButton
                    variant="ghost"
                    size="sm"
                    disabled={!canEditImg}
                    onClick={() => onPickMedia('featured_image', 'image')}
                    className="group relative !h-auto w-full overflow-hidden !rounded-lg border border-zinc-200 bg-zinc-50 !p-0 text-left disabled:cursor-default"
                    title={canEditImg ? __('Click to change featured image') : undefined}
                  >
                    <img
                      src={mediaThumbnailUrl(imgId)}
                      alt={__('Featured image')}
                      className="max-h-48 w-full object-cover transition-opacity group-hover:opacity-90"
                    />
                  </AdminButton>
                  {canEditImg && (
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <AdminButton
                        variant="secondary"
                        size="sm"
                        onClick={() => onPickMedia('featured_image', 'image')}
                      >
                        {__('Change image')}
                      </AdminButton>
                      <AdminButton
                        variant="ghost"
                        size="sm"
                        onClick={() => {
                          onFieldChange('featured_image', '');
                          onFieldClear('featured_image');
                        }}
                        className="px-1.5 text-rose-600 hover:bg-rose-50 hover:text-rose-700"
                      >
                        {__('Remove featured image')}
                      </AdminButton>
                    </div>
                  )}
                </>
              ) : (
                <AdminButton
                  variant="secondary"
                  size="sm"
                  disabled={!canEditImg}
                  onClick={() => onPickMedia('featured_image', 'image')}
                  className="!h-auto w-full flex-col gap-1 rounded-lg border-dashed bg-zinc-50/70 px-3 py-5 text-zinc-600 hover:border-od-accent hover:bg-od-accent-soft/20 hover:text-od-accent"
                >
                  <span>{__('+ Choose featured image')}</span>
                </AdminButton>
              )}
              {imgErr && <p className="text-xs font-medium text-rose-700" role="alert">{imgErr}</p>}
            </div>
          );
        }
        case 'excerpt':
          return config.effective_fields.excerpt ? (
            renderSlice(['excerpt'])
          ) : (
            <p className="text-xs text-zinc-500">{__("Excerpt field is not enabled.")}</p>
          );
        case 'seo':
          return <EntrySeoPanel workspace={seoWorkspace} title={seoTitle} description={seoDescription} image={seoOgImageId} canonical={seoCanonical} noindex={seoNoindex} csrfToken={csrfToken} onChange={onSeoChange} onError={onApiError} />;
        case 'publish_box':
          return (
            <PublishBoxPanel
              entryId={entryId}
              publicationStatus={publicationStatus}
              persistedStatus={persistedStatus}
              isDraftPublish={isDraftPublish}
              isPublic={isPublic}
              publicUrl={publicPath}
              draftPreviewPath={draftPreviewPath}
              createdAt={createdAt}
              updatedAt={updatedAt}
              onCreatedAtChange={onCreatedAtChange}
              onUpdatedAtChange={onUpdatedAtChange}
              revisionsControlNode={revisionsControlNode}
              onPublicationStatusChange={onPublicationStatusChange}
              onSave={onSave}
              onDelete={onDelete}
              onDiscard={onDiscardChanges}
              canDiscard={canDiscard}
              hasStaleConflict={hasStaleConflict}
              saving={saving}
              dirty={dirty}
            />
          );
        case 'page_attributes':
          return (
            <div className="space-y-3" data-testid="page-attributes-panel">
              {isHierarchical && (
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700" htmlFor="entry-parent-selector">
                  <span>{__("Parent entry")}</span>
                  <select
                    id="entry-parent-selector"
                    className={ADMIN_CONTROL_CLASS}
                    value={parentId ?? ''}
                    disabled={saving}
                    onChange={e => onParentIdChange?.(e.target.value ? Number(e.target.value) : null)}
                  >
                    <option value="">{__("(No parent — top level)")}</option>
                    {parentOptions
                      .filter(opt => opt.id !== entryId)
                      .map(opt => (
                        <option key={opt.id} value={opt.id}>
                          {metadataLabel(opt, 'title', opt.title)} (#{opt.id})
                        </option>
                      ))}
                  </select>
                </label>
              )}
              {(supportsMenuOrder || isHierarchical) && (
                <label className="flex flex-col gap-1 text-xs font-medium text-zinc-700" htmlFor="entry-menu-order-input">
                  <span>{__("Order")}</span>
                  <input
                    id="entry-menu-order-input"
                    type="number"
                    step={1}
                    className="h-9 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent"
                    value={menuOrder}
                    disabled={saving}
                    onChange={e => {
                      const val = Number.parseInt(e.target.value, 10);
                      onMenuOrderChange?.(Number.isFinite(val) ? val : 0);
                    }}
                  />
                </label>
              )}
              {templatePanelNode && <div>{templatePanelNode}</div>}
              {!isHierarchical && !supportsMenuOrder && !templatePanelNode && (
                <p className="text-xs text-zinc-500">{__("No extension properties.")}</p>
              )}
            </div>
          );
        case 'taxonomies':
          return config.taxonomies.length > 0 ? (
            <div data-testid="single-edit-terms">
              <TermPicker userId={userId} userRole={userRole} csrfToken={csrfToken} selectedIds={termIds} disabled={saving}
                typeKey={config.type_key} locale={locale} allowedKinds={config.taxonomies}
                variant="cards"
                primaryCategoryTermId={config.type_key === 'post' && config.taxonomies.includes('category')
                  ? primaryCategoryTermId : null}
                onPrimaryCategoryChange={config.type_key === 'post' && config.taxonomies.includes('category')
                  ? onPrimaryCategoryChange : undefined}
                onApiError={onApiError} onChange={onTermIdsChange} />
            </div>
          ) : null;
        default:
          return <p className="text-xs text-zinc-500">{__('System panel:')}{' '}{kind.core_key}</p>;
      }
    }

    if (kind.kind === 'content_fields') {
      const groupedKeys = new Set(proj.subgroups.flatMap(sg => sg.field_keys));
      const ungroupedKeys = proj.field_keys.filter(k => !groupedKeys.has(k));
      return (
        <div className="space-y-4">
          {proj.subgroups.map(sg => (
            <div key={sg.subgroup_id} className="space-y-2 rounded border border-zinc-200 bg-zinc-50 p-2.5">
              <div className="text-xs font-semibold text-zinc-700">{metadataLabel(sg, 'title', sg.title)}</div>
              {renderSlice(sg.field_keys)}
            </div>
          ))}
          {ungroupedKeys.length > 0 && renderSlice(ungroupedKeys, proj.subgroups.length === 0)}
        </div>
      );
    }

    if (kind.kind === 'action') {
      const pluginId = proj.panel.owner.kind === 'plugin' ? (proj.panel.owner.id ?? '') : '';
      const busy = Boolean(actionBusy[proj.panel.panel_id]);
      const output = actionOutputs[proj.panel.panel_id];
      return (
        <div className="space-y-2" data-testid={`action-panel-${proj.panel.panel_id}`}>
          <AdminButton
            variant="secondary"
            size="sm"
            loading={busy}
            disabled={!pluginId}
            onClick={() => onRunAction(pluginId, kind.action_id, proj.panel.panel_id)}
          >
            {busy ? __('Running...') : kind.button_label}
          </AdminButton>
          {output && (
            <pre className="max-h-32 overflow-auto rounded border border-zinc-200 bg-zinc-50 p-2 font-mono text-[11px] text-zinc-800">
              {output}
            </pre>
          )}
        </div>
      );
    }

    if (kind.kind === 'plugin_metabox') {
      return <PluginMetaboxPanel key={`metabox-${entryId ?? 'new'}-${discardEpoch}`}
        panelId={proj.panel.panel_id} pluginId={kind.plugin_id}
        title={metadataLabel(proj.panel, 'title', proj.panel.title)}
        renderRoutePath={kind.render_route_path} fields={kind.fields ?? []} height={kind.height} editable={kind.editable}
        typeKey={config.type_key} entryId={entryId} values={metaboxValues[proj.panel.panel_id] ?? {}}
        error={metaboxErrors[proj.panel.panel_id]} registry={metaboxRegistry}
        onValuesChange={(pid, next) => onMetaboxValuesChange?.(pid, next)} onMarkDirty={() => onMetaboxDirty?.()} />;
    }

    return null;
  };

  const renderRegion = (
    regionName: 'main_top' | 'main_primary' | 'main_bottom' | 'sidebar',
    panels: EffectivePanelProjection[],
    className: string,
  ) => {
    const visiblePanels = panels.filter(p => p.placement.enabled);
    const hasFeaturedPanel = regionName === 'sidebar'
      && visiblePanels.some(p => p.panel.kind.kind === 'core_built_in' && p.panel.kind.core_key === 'featured_image');
    return (
      <div className={className} data-region={regionName}>
        {regionName === 'sidebar' && !hasFeaturedPanel && commerceGalleryPanelNode}
        {visiblePanels.map(proj => {
          const isCollapsed = collapsedPanels[proj.panel.panel_id] ?? proj.placement.collapsed_by_default;
          const isChromelessPanel =
            (proj.panel.kind.kind === 'core_built_in' &&
              (proj.panel.kind.core_key === 'title_slug' || proj.panel.kind.core_key === 'taxonomies')) ||
            (proj.panel.kind.kind === 'content_fields' &&
              proj.panel.presentation?.style === 'seamless');
          const afterFeaturedGallery = regionName === 'sidebar'
            && proj.panel.kind.kind === 'core_built_in'
            && proj.panel.kind.core_key === 'featured_image'
            ? commerceGalleryPanelNode
            : null;
          return (
            <React.Fragment key={proj.panel.panel_id}>
              <section
                className={isChromelessPanel ? '' : 'rounded-xl border border-zinc-200 bg-white p-4'}
                data-panel-id={proj.panel.panel_id}
                data-panel-style={proj.panel.presentation?.style ?? 'card'}
              >
                {!isChromelessPanel && (
                  <div className="flex items-center justify-between gap-2">
                    <h3 className="text-sm font-semibold text-zinc-900">{metadataLabel(proj.panel, 'title', proj.panel.title)}</h3>
                    {proj.panel.collapsible && (
                      <AdminButton
                        variant="ghost"
                        size="sm"
                        aria-expanded={!isCollapsed}
                        onClick={() => onToggleCollapse(proj.panel.panel_id)}
                        className="text-zinc-500 hover:text-zinc-900"
                      >
                        {isCollapsed ? __('Expand') : __('Collapse')}
                      </AdminButton>
                    )}
                  </div>
                )}
                {!isCollapsed && <div className={isChromelessPanel ? '' : 'mt-3'}>{renderPanelBody(proj)}</div>}
              </section>
              {afterFeaturedGallery}
            </React.Fragment>
          );
        })}
      </div>
    );
  };

  const hasPageAttributesPanel = config.regions.sidebar.some(
    p => p.panel.kind.kind === 'core_built_in' && p.panel.kind.core_key === 'page_attributes',
  );

  return (
    <div className="space-y-4" data-testid="single-edit-5-regions">
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-12 lg:items-start">
        <div className="min-w-0 space-y-6 lg:col-span-8">
          {renderRegion('main_top', config.regions.main_top, 'space-y-4')}
          {renderRegion('main_primary', config.regions.main_primary, 'space-y-4')}
          {commercePanelNode}
          {renderRegion('main_bottom', config.regions.main_bottom, 'space-y-4')}
        </div>
        <div className="min-w-0 space-y-4 lg:col-span-4 lg:sticky lg:top-20 lg:self-start">
          {translationPanelNode}
          {renderRegion('sidebar', config.regions.sidebar, 'space-y-4')}
          {templatePanelNode && !hasPageAttributesPanel && (
            <section className="rounded-xl border border-zinc-200 bg-white p-4">
              <h3 className="text-sm font-semibold text-zinc-900">{_x('Template', 'feature.common')}</h3>
              <div className="mt-3">{templatePanelNode}</div>
            </section>
          )}
        </div>
      </div>
    </div>
  );
};
