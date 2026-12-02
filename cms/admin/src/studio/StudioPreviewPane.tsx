import { sameSitePreviewHref } from '../builder/previewFrameHelpers.ts';
import React, { useEffect, useState } from 'react';
import { locate, nodeTitle } from '../builder/document.ts';
import type { TemplatePreviewEntry, TemplatePreviewTerm } from '../api/builder.ts';
import type { StudioTargetItem } from '../api/studio.ts';
import { BuilderPreviewFrame } from '../builder/BuilderPreviewFrame.tsx';
import type { BuilderDocument, BuilderViewport } from '../builder/document.ts';
import { __ } from '../i18n/index.tsx';
import type { StudioPanelId } from '../shell/router.ts';
import { StudioSamplePickerBar } from './StudioSamplePickerBar.tsx';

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
  sampleMode?: string | null;
  publicSource?: string | null;
  publicSampleUrl?: string | null;
  previewScope: string;
  onOpenSource?: (target: string) => void;
  isMode2: boolean;
  panel: StudioPanelId;
  selectedTarget: StudioTargetItem | null;
  templateEditingEnabled: boolean;
  activeSelectedId: string | null;
  activeDoc: BuilderDocument;
  effectivePreviewLocale: string;
  previewEntry: TemplatePreviewEntry | null;
  previewTerm: TemplatePreviewTerm | null;
  onChangePreviewEntry: (next: TemplatePreviewEntry | null) => void;
  onChangePreviewTerm: (next: TemplatePreviewTerm | null) => void;
  disableSamplePicker: boolean;
  onSelectNode: (id: string) => void;
  onEditNode: (id: string) => void;
  onOpenNodeMenu: (id: string, mode: 'open' | 'toggle', anchor?: { x: number; y: number } | null) => void;
  onApiError: (error: unknown, fallback: string) => void;
  resizing?: boolean;
}

export const StudioPreviewPane: React.FC<StudioPreviewPaneProps> = ({
  active,
  onNavigateHref,
  mobilePane,
  viewport,
  loading,
  previewLoading,
  previewHtml,
  sampleMode,
  publicSource,
  publicSampleUrl,
  previewScope,
  onOpenSource,
  isMode2,
  panel,
  selectedTarget,
  templateEditingEnabled,
  activeSelectedId,
  activeDoc,
  effectivePreviewLocale,
  previewEntry,
  previewTerm,
  onChangePreviewEntry,
  onChangePreviewTerm,
  disableSamplePicker,
  onSelectNode,
  onEditNode,
  onOpenNodeMenu,
  onApiError,
  resizing = false,
}) => {
  const [browseLinks, setBrowseLinks] = useState(false);
  useEffect(() => { setBrowseLinks(false); }, [previewScope]);
  const publicUrl = publicSampleUrl ? sameSitePreviewHref(publicSampleUrl, window.location.origin) : null;
  const [hoverId, setHoverId] = useState<string | null>(null);
  const hovered = hoverId ? locate(activeDoc, hoverId) : null;
  const PreviewTag: 'main' | 'div' = active ? 'main' : 'div';
  return (
    <PreviewTag
      className={`min-w-0 flex-1 flex-col overflow-hidden md:flex ${mobilePane === 'preview' ? 'flex' : 'hidden'} ${viewport === 'desktop' ? 'bg-white' : 'bg-zinc-200/70'} ${resizing ? 'pointer-events-none select-none' : ''}`}
    >
      <div className="flex items-center justify-between gap-2 border-b bg-white px-3 py-1 text-xs" data-testid="studio-preview-toolbar">
        <span>{hovered ? nodeTitle(hovered, []) : __('Preview')}{sampleMode ? ` · ${sampleMode === 'real' ? __('Real content') : __('Sample content')}` : ''}{viewport !== 'desktop' ? ` · ${__('Fit to width')}` : ''}</span>
        {!publicUrl && selectedTarget && <button type="button" disabled title={__('A public page is unavailable for this sample.')}>{__('Open public page')}</button>}
        {publicUrl && <a href={publicUrl.href} target="_blank" rel="noopener noreferrer" className="text-blue-700 underline">{__('Open public page')}</a>}
        <div role="group" aria-label={__('Preview mode')} className="flex rounded border p-0.5">
          <button type="button" aria-pressed={!browseLinks} className={!browseLinks ? 'rounded bg-blue-100 px-2 py-1' : 'px-2 py-1'} onClick={() => setBrowseLinks(false)}>{__('Edit')}</button>
          <button type="button" aria-pressed={browseLinks} className={browseLinks ? 'rounded bg-blue-100 px-2 py-1' : 'px-2 py-1'} onClick={() => setBrowseLinks(true)}>{__('Interaction')}</button>
        </div>
      </div>
      {!isMode2 && selectedTarget && selectedTarget.target.kind !== 'part' && publicSource && publicSource !== selectedTarget?.canonical_target_key && <button type="button" className="border-b bg-amber-50 px-3 py-2 text-left text-xs" onClick={() => onOpenSource?.(publicSource)}>{__('The public sample uses another layout')}: {publicSource} · {__('Open layout')}</button>}
      {browseLinks && <p className="border-b bg-sky-50 px-3 py-2 text-xs text-sky-900">{__('Test native menus and block interactions. Theme scripts run on the public page; form submission is disabled here.')}</p>}
      {!isMode2 && panel === 'templates' && selectedTarget && (
        <StudioSamplePickerBar
          target={selectedTarget.part_editor?.data_context === 'entry' ? { ...selectedTarget, target: { kind: 'single' } } : selectedTarget.part_editor?.data_context === 'taxonomy' ? { ...selectedTarget, target: { kind: 'taxonomy' } } : selectedTarget}
          previewLocale={effectivePreviewLocale}
          previewEntry={previewEntry}
          previewTerm={previewTerm}
          onChangePreviewEntry={onChangePreviewEntry}
          onChangePreviewTerm={onChangePreviewTerm}
          disabled={disableSamplePicker}
        />
      )}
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
            onHoverNode={setHoverId}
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
