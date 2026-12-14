import React from 'react';
import type { StudioTargetItem } from '../api/studio.ts';
import { BuilderPreviewFrame } from '../builder/BuilderPreviewFrame.tsx';
import type { BuilderDocument, BuilderViewport } from '../builder/document.ts';
import { __ } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import type { StudioPanelId } from '../shell/router.ts';
import type { StudioPreviewSwitcherOption } from './studioTemplateGroups.ts';

function previewOptionText(option: StudioPreviewSwitcherOption): string {
  switch (option.labelKey) {
    case 'homepage': return __('Homepage');
    case 'sample_page': return __('Sample Page');
    case 'blog_archive': return __('Blog archive');
    case 'blog_post': return __('Blog post');
    case 'shop': return __('Shop');
    case 'product_page': return __('Product page');
    case 'search': return __('Search');
    case 'not_found': return __('404 page');
    default: return metadataLabel(option.item, 'label', option.item.label);
  }
}

export const StudioMobileViewTabs: React.FC<{
  mobilePane: 'controls' | 'preview';
  onMobilePaneChange: (pane: 'controls' | 'preview') => void;
}> = ({ mobilePane, onMobilePaneChange }) => (
  <div
    className="flex items-center gap-1 border-b border-zinc-200 bg-white px-3 py-1.5 md:hidden"
    role="tablist"
    aria-label={__("Studio mobile view")}
  >
    <button
      type="button"
      role="tab"
      aria-selected={mobilePane === 'controls'}
      onClick={() => onMobilePaneChange('controls')}
      className={`flex-1 rounded-md px-3 py-1.5 text-xs font-semibold transition-colors ${mobilePane === 'controls' ? 'bg-zinc-900 text-white' : 'bg-zinc-100 text-zinc-700'}`}
    >
      {__("Controls")}
    </button>
    <button
      type="button"
      role="tab"
      aria-selected={mobilePane === 'preview'}
      onClick={() => onMobilePaneChange('preview')}
      className={`flex-1 rounded-md px-3 py-1.5 text-xs font-semibold transition-colors ${mobilePane === 'preview' ? 'bg-zinc-900 text-white' : 'bg-zinc-100 text-zinc-700'}`}
    >
      {__("Preview")}
    </button>
  </div>
);

export interface StudioPreviewPaneProps {
  onNavigateHref: (href: string) => void;
  active: boolean;
  mobilePane: 'controls' | 'preview';
  viewport: BuilderViewport;
  loading: boolean;
  previewLoading: boolean;
  previewHtml: string;
  publicSource?: string | null;
  onOpenSource?: (target: string) => void;
  isMode2: boolean;
  panel: StudioPanelId;
  selectedTarget: StudioTargetItem | null;
  templateEditingEnabled: boolean;
  activeSelectedId: string | null;
  activeDoc: BuilderDocument;
  onSelectNode: (id: string) => void;
  onEditNode: (id: string) => void;
  onOpenNodeMenu: (id: string, mode: 'open' | 'toggle', anchor?: { x: number; y: number } | null) => void;
  onApiError: (error: unknown, fallback: string) => void;
  resizing?: boolean;
  previewSwitcherOptions?: readonly StudioPreviewSwitcherOption[];
  activePreviewTargetKey?: string | null;
  onChangePreviewTargetKey?: (targetKey: string) => void;
  publicSampleUrl?: string | null;
}

export const StudioPreviewPane: React.FC<StudioPreviewPaneProps> = ({
  active,
  onNavigateHref,
  mobilePane,
  viewport,
  loading,
  previewLoading,
  previewHtml,
  publicSource,
  onOpenSource,
  isMode2,
  panel,
  selectedTarget,
  templateEditingEnabled,
  activeSelectedId,
  activeDoc,
  onSelectNode,
  onEditNode,
  onOpenNodeMenu,
  onApiError,
  resizing = false,
  previewSwitcherOptions,
  activePreviewTargetKey,
  onChangePreviewTargetKey,
  publicSampleUrl,
}) => {
  const browseLinks = false;
  const PreviewTag: 'main' | 'div' = active ? 'main' : 'div';
  const showSwitcherBar = !isMode2 && ((previewSwitcherOptions && previewSwitcherOptions.length > 0) || Boolean(publicSampleUrl));
  return (
    <PreviewTag
      className={`min-w-0 flex-1 flex-col overflow-hidden md:flex ${mobilePane === 'preview' ? 'flex' : 'hidden'} ${viewport === 'desktop' ? 'bg-white' : 'bg-zinc-200/70'} ${resizing ? 'pointer-events-none select-none' : ''}`}
    >
      {showSwitcherBar ? (
        <div
          data-testid="studio-preview-switcher-bar"
          className="flex h-9 shrink-0 items-center justify-between gap-3 border-b border-zinc-200 bg-zinc-50 px-3"
        >
          <div className="flex min-w-0 items-center gap-2">
            {previewSwitcherOptions && previewSwitcherOptions.length > 0 && onChangePreviewTargetKey ? (
              <>
                <span className="text-[11px] font-medium text-zinc-500">{__('Previewing')}</span>
                <select
                  data-testid="studio-preview-target-select"
                  aria-label={__('Previewing page')}
                  value={activePreviewTargetKey ?? previewSwitcherOptions[0]?.key ?? ''}
                  onChange={event => onChangePreviewTargetKey(event.target.value)}
                  className="h-7 max-w-[220px] rounded border border-zinc-200 bg-white px-2 text-xs font-medium text-zinc-800 focus:border-od-accent focus:outline-none"
                >
                  {previewSwitcherOptions.map(option => (
                    <option key={option.key} value={option.key}>
                      {previewOptionText(option)}
                    </option>
                  ))}
                </select>
              </>
            ) : null}
          </div>
          {publicSampleUrl ? (
            <a
              href={publicSampleUrl}
              target="_blank"
              rel="noopener noreferrer"
              data-testid="studio-preview-open-live"
              className="shrink-0 text-xs font-medium text-zinc-600 no-underline transition-colors hover:text-zinc-950"
            >
              {__('Open live page')} ↗
            </a>
          ) : null}
        </div>
      ) : null}
      {!isMode2 && selectedTarget && selectedTarget.target.kind !== 'part' && publicSource && publicSource !== selectedTarget?.canonical_target_key && <button type="button" className="border-b bg-amber-50 px-3 py-2 text-left text-xs" onClick={() => onOpenSource?.(publicSource)}>{__('The public sample uses another layout')}: {publicSource} · {__('Open layout')}</button>}
      <div className={'min-h-0 flex-1 overflow-auto ' + (viewport === 'desktop' ? 'p-0' : 'p-0 sm:p-4')}>
        {previewHtml ? (
          <BuilderPreviewFrame
            html={previewHtml}
            viewport={viewport}
            interactive={browseLinks || isMode2 || Boolean(panel === 'templates' && selectedTarget && templateEditingEnabled)}
            selectedId={activeSelectedId}
            document={activeDoc}
            browseLinks={browseLinks}
            onNavigateHref={onNavigateHref}
            onHoverNode={() => {}}
            onSelectNode={onSelectNode}
            onEditNode={onEditNode}
            onOpenNodeMenu={onOpenNodeMenu}
            onApiError={onApiError}
            title={isMode2 ? __("Content preview") : __("Website preview")}
            className="h-full w-full"
            frameClassName={
              viewport === 'desktop'
                ? '!h-full !w-full !border-0 !rounded-none !shadow-none'
                : '!h-full min-h-[540px] !border border-zinc-300 rounded-lg shadow-sm'
            }
          />
        ) : (
          <div className="flex h-full min-h-[360px] items-center justify-center bg-white p-8 text-center text-sm text-zinc-500">
            {loading || previewLoading ? __("Preparing live preview…") : __("No preview content for this target yet.")}
          </div>
        )}
      </div>
    </PreviewTag>
  );
};
