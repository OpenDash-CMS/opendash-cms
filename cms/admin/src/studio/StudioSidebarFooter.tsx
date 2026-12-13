import { metadataLabel } from '../i18n/metadata.ts';
import { useI18n } from '../i18n/index.tsx';
import React from 'react';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { type BuilderViewport } from '../builder/document.ts';
import { sameSitePreviewHref } from '../builder/previewFrameHelpers.ts';
import { formatRevisionTimestamp, type AutosaveState } from '../features/revisions/types.ts';
export type StudioSavePolicy =
  | { mode: 'customizer' }
  | {
      mode: 'entry';
      isPrivatePattern?: boolean;
      publicationPolicy: 'immediate' | 'draft_publish';
      publicationStatus: 'draft' | 'published' | string;
    };

interface Props {
  saving: boolean;
  busy?: boolean;
  viewport: BuilderViewport;
  onViewportChange: (viewport: BuilderViewport) => void;
  canShowUndo: boolean;
  canUndo: boolean;
  canRedo: boolean;
  onUndo?: () => void;
  onRedo?: () => void;
  savePolicy: StudioSavePolicy;
  canSave: boolean;
  onSaveCustomizer?: () => void;
  onSaveEntry?: (intent?: 'draft' | 'published') => void;
  showPatternButton?: boolean;
  onOpenPatternLibrary?: () => void;
  patternDisabled?: boolean;
  publicSampleUrl?: string | null;
  autosaveState?: AutosaveState;
}

export const StudioSidebarFooter: React.FC<Props> = ({
  saving, busy = false, viewport, onViewportChange, canShowUndo,
  canUndo, canRedo, onUndo, onRedo, savePolicy, canSave, onSaveCustomizer, onSaveEntry,
  publicSampleUrl = null,
  autosaveState,
}) => {
  const { __, _x } = useI18n();
  const disabled = saving || busy;
  const publicUrl = publicSampleUrl && typeof window !== 'undefined'
    ? sameSitePreviewHref(publicSampleUrl, window.location.origin)
    : null;
  const unavailablePublicTitle =
    savePolicy.mode === 'entry'
      ? savePolicy.isPrivatePattern
        ? __("Private patterns do not have a public URL.")
        : savePolicy.publicationStatus === 'draft'
          ? __("Publish this content to open its public page.")
          : __("A public page is unavailable for this entry.")
      : __("A public page is unavailable for this sample.");
  const autosaveStatusText =
    savePolicy.mode === 'entry' && autosaveState
      ? autosaveState.status === 'saving'
        ? __("Autosaving…")
        : autosaveState.status === 'saved' && autosaveState.savedAt
          ? __("Autosaved at {{value1}}", {
              value1: formatRevisionTimestamp(autosaveState.savedAt),
            }) +
            (autosaveState.isStaleBase ? ` · ${__("Stale base version")}` : '')
          : ''
      : '';
  return (
    <footer className="shrink-0 space-y-1.5 border-t border-zinc-200 bg-white p-2.5" data-testid="studio-sidebar-footer">
      <div className="flex items-center justify-between gap-2">
        {canShowUndo ? (
          <div className="flex items-center gap-1">
            <AdminButton variant="ghost" size="sm" className="border border-zinc-200" disabled={disabled || !canUndo}
              onClick={onUndo} title={__("Undo (Ctrl/Cmd+Z)")} aria-label={__("Undo (Ctrl+Z)")} data-testid="studio-undo-btn">↶</AdminButton>
            <AdminButton variant="ghost" size="sm" className="border border-zinc-200" disabled={disabled || !canRedo}
              onClick={onRedo} title={__("Redo (Ctrl/Cmd+Shift+Z)")} aria-label={__("Redo (Ctrl+Shift+Z)")} data-testid="studio-redo-btn">↷</AdminButton>
          </div>
        ) : <span />}
        <div className="flex items-center gap-0.5 rounded-lg border border-zinc-200 bg-zinc-50 p-0.5" role="group" aria-label={__("Select viewport")}>
          {([
            { value: 'desktop', label: __("Desktop"), icon: <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="2" y="3" width="20" height="14" rx="2" /><line x1="8" y1="21" x2="16" y2="21" /><line x1="12" y1="17" x2="12" y2="21" /></svg> },
            { value: 'tablet', label: __("Tablet"), icon: <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="4" y="2" width="16" height="20" rx="2" /><line x1="12" y1="18" x2="12.01" y2="18" /></svg> },
            { value: 'mobile', label: __("Mobile"), icon: <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="6" y="2" width="12" height="20" rx="2" /><line x1="12" y1="18" x2="12.01" y2="18" /></svg> },
          ] as const).map(item => (
            <button key={item.value} type="button" aria-pressed={viewport === item.value}
              data-testid={`studio-viewport-${item.value}`} onClick={() => onViewportChange(item.value)}
              title={metadataLabel(item, 'label', item.label)} aria-label={metadataLabel(item, 'label', item.label)}
              className={'flex h-7 w-8 items-center justify-center rounded-md transition-colors ' +
                (viewport === item.value ? 'bg-white text-zinc-950 shadow-xs ring-1 ring-zinc-200' : 'text-zinc-500 hover:text-zinc-950')}>
              {item.icon}
            </button>
          ))}
        </div>
      </div>
      {savePolicy.mode === 'entry' && autosaveState && (
        <div className="space-y-0.5">
          <div
            role="status"
            aria-live="polite"
            data-testid="studio-autosave-status"
            className={
              autosaveStatusText
                ? autosaveState.status === 'saved'
                  ? 'text-[11px] font-medium text-emerald-700'
                  : 'text-[11px] text-zinc-600'
                : 'sr-only'
            }
          >
            {autosaveStatusText}
          </div>
          {autosaveState.status === 'error' && (
            <div
              role="alert"
              data-testid="studio-autosave-error"
              className="text-[11px] font-medium text-rose-700"
            >
              {autosaveState.errorMessage || __("Autosave failed.")}
            </div>
          )}
        </div>
      )}
      <div className="flex items-center gap-1.5">
        {savePolicy.mode === 'customizer' ? (
          <AdminButton variant="primary" size="sm" className="flex-1" disabled={disabled || !canSave}
            onClick={onSaveCustomizer} data-testid="studio-save-btn">{saving ? __("Saving…") : __("Save changes")}</AdminButton>
        ) : savePolicy.isPrivatePattern ? (
          <AdminButton variant="primary" size="sm" className="flex-1" disabled={disabled || !canSave}
            onClick={() => onSaveEntry?.()} data-testid="studio-save-btn">{saving ? __("Saving…") : __("Save pattern")}</AdminButton>
        ) : savePolicy.publicationPolicy === 'immediate' ? (
          <AdminButton variant="primary" size="sm" className="flex-1" disabled={disabled || !canSave}
            onClick={() => onSaveEntry?.()} data-testid="studio-save-btn">{saving ? __("Saving…") : __("Save and update")}</AdminButton>
        ) : savePolicy.publicationStatus === 'draft' ? (
          <>
            <AdminButton variant="secondary" size="sm" className="flex-1" disabled={disabled || !canSave}
              onClick={() => onSaveEntry?.('draft')} data-testid="studio-save-draft-btn">{saving ? __("Saving…") : _x("Save draft", "studio.save_draft")}</AdminButton>
            <AdminButton variant="primary" size="sm" className="flex-1" disabled={disabled}
              onClick={() => onSaveEntry?.('published')} data-testid="studio-publish-btn">{__("Publish")}</AdminButton>
          </>
        ) : (
          <AdminButton variant="primary" size="sm" className="flex-1" disabled={disabled || !canSave}
            onClick={() => onSaveEntry?.('published')} data-testid="studio-save-btn">{saving ? __("Saving…") : __("Update published content")}</AdminButton>
        )}
        {publicUrl ? (
          <a href={publicUrl.href} target="_blank" rel="noopener noreferrer"
            title={__("Open public page")} aria-label={__("Open public page")}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-zinc-300 bg-white text-zinc-700 hover:bg-zinc-50 hover:text-zinc-950">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" /><polyline points="15 3 21 3 21 9" /><line x1="10" y1="14" x2="21" y2="3" /></svg>
          </a>
        ) : (
          <button type="button" disabled title={unavailablePublicTitle} aria-label={__("Open public page")}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 text-zinc-400 opacity-60">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" /><polyline points="15 3 21 3 21 9" /><line x1="10" y1="14" x2="21" y2="3" /></svg>
          </button>
        )}
      </div>
    </footer>
  );
};
