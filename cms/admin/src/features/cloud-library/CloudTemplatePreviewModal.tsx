import { useEffect, useRef, useState } from 'react';
import {
  AdminAlert,
  AdminBadge,
  AdminButton,
  AdminTabs,
  type AdminTabItem,
} from '../../components/AdminPrimitives.tsx';
import { ModalDialog, ModalDialogHeader } from '../../components/ModalDialog.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { CloudCatalogItem } from '../../api/cloudLibrary.ts';

interface Props {
  item: CloudCatalogItem;
  mode: 'studio' | 'admin';
  csrfToken: string | null;
  canSavePattern: boolean;
  allowPageSections?: boolean;
  categoryLabel?: string;
  collectionLabel?: string;
  busy: boolean;
  onClose: () => void;
  onInsertCopy?: (item: CloudCatalogItem) => void;
  onSavePattern?: (item: CloudCatalogItem) => void;
  onCreateDraftPage?: (item: CloudCatalogItem) => void;
  onNavigateHash?: (hash: string) => void;
}

export function isSafePreviewUrl(raw: string | null | undefined): raw is string {
  if (!raw) return false;
  return raw.startsWith('/') || raw.startsWith('https://') || raw.startsWith('http://');
}

export function CloudTemplatePreviewModal({
  item,
  mode,
  csrfToken,
  canSavePattern,
  allowPageSections = true,
  categoryLabel,
  collectionLabel,
  busy,
  onClose,
  onInsertCopy,
  onSavePattern,
  onCreateDraftPage,
  onNavigateHash,
}: Props) {
  const { __ } = useI18n();
  const [viewport, setViewport] = useState<'desktop' | 'mobile'>('desktop');
  const [imgFailed, setImgFailed] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setImgFailed(false);
    if (scrollRef.current) {
      scrollRef.current.scrollTop = 0;
    }
  }, [viewport, item.slug]);

  const previewTitle = item.title;
  const previewDesc = item.description ?? '';
  const previewCat = item.category;
  const previewCol = item.collection ?? '';
  const previewKind = item.kind;
  const requiredBlocks = item.required_blocks;
  const blockCount = item.block_count;
  const savedPatternId = item.saved_pattern_id ?? null;
  const minCmsVersion = item.min_cms_version ?? '';
  const compat = item.compatibility;
  const missingBlocks = compat.missing_blocks;
  const isCompatible = compat.compatible;
  const needsUpdate = compat.requires_newer_cms;
  const hasListBlock = requiredBlocks.includes('core/list');
  const allowSaveAsPattern = isCompatible && canSavePattern && Boolean(csrfToken) && !hasListBlock;
  const allowInsert = isCompatible && Boolean(csrfToken) && (allowPageSections || !hasListBlock);
  const allowAction = isCompatible && Boolean(csrfToken);

  const desktopSrc = isSafePreviewUrl(item.preview_url) ? item.preview_url : null;
  const mobileSrc = isSafePreviewUrl(item.mobile_preview_url) ? item.mobile_preview_url : desktopSrc;
  const activeSrc = viewport === 'mobile' ? mobileSrc : desktopSrc;

  const viewportTabs: AdminTabItem<'desktop' | 'mobile'>[] = [
    { id: 'desktop', label: __("Desktop") },
    { id: 'mobile', label: __("Mobile") },
  ];

  return (
    <ModalDialog
      onClose={onClose}
      busy={busy}
      testId="cloud-template-preview-modal"
      title={previewTitle}
      maxWidthClass="w-[min(60rem,calc(100vw-2rem))]"
    >
      <ModalDialogHeader
        title={previewTitle}
        onClose={onClose}
        busy={busy}
        actions={(
          <AdminTabs
            tabs={viewportTabs}
            activeId={viewport}
            onChange={setViewport}
            ariaLabel={__("Preview viewport")}
            idPrefix="cloud-preview-vp"
          />
        )}
      />

      <div className="space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <AdminBadge tone="neutral">
            {previewKind === 'page' ? __("Full page") : __("Section")}
          </AdminBadge>
          <AdminBadge tone="neutral">{categoryLabel || previewCat}</AdminBadge>
          {previewCol && <AdminBadge tone="neutral">{collectionLabel || previewCol}</AdminBadge>}
          <AdminBadge tone="neutral">{__("{{count}} blocks", { count: blockCount })}</AdminBadge>
          {savedPatternId !== null && <AdminBadge tone="success">{__("Saved to Patterns")}</AdminBadge>}
        </div>

        {previewDesc && <p className="text-sm text-zinc-600">{previewDesc}</p>}

        {!isCompatible && (
          <AdminAlert tone="warning">
            {needsUpdate
              ? __("Requires OpenDash CMS v{{version}} or newer.", { version: minCmsVersion || 'latest' })
              : __("Missing required blocks: {{blocks}}", { blocks: missingBlocks.join(', ') })}
          </AdminAlert>
        )}
        {isCompatible && hasListBlock && ((mode === 'admin' && canSavePattern) || (mode === 'studio' && !allowPageSections)) && (
          <AdminAlert tone="info" data-testid="cloud-preview-list-note">
            {__("Templates containing core/list cannot be saved as reusable Patterns, and can only be inserted where post lists are allowed.")}
          </AdminAlert>
        )}

        <div ref={scrollRef} className="max-h-[50vh] overflow-y-auto rounded-xl border border-zinc-200 bg-zinc-50 p-3">
          {activeSrc && !imgFailed ? (
            <div className={viewport === 'mobile' ? 'mx-auto max-w-[390px] overflow-hidden rounded-lg border border-zinc-200 bg-white' : 'w-full overflow-hidden rounded-lg border border-zinc-200 bg-white'}>
              <img
                src={activeSrc}
                alt={__("Preview: {{title}}", { title: previewTitle })}
                className="block h-auto w-full"
                onError={() => setImgFailed(true)}
              />
            </div>
          ) : (
            <div className="flex min-h-[200px] items-center justify-center rounded-lg border border-dashed border-zinc-300 bg-white p-6 text-center text-sm text-zinc-500">
              {__("Visual preview image unavailable; template structure and media assets are verified on import.")}
            </div>
          )}
        </div>

        {requiredBlocks.length > 0 && (
          <div className="space-y-1">
            <p className="text-xs font-semibold uppercase tracking-wide text-zinc-500">
              {__("Required Core blocks")}
            </p>
            <div className="flex flex-wrap gap-1.5">
              {requiredBlocks.map(blockId => (
                <code
                  key={blockId}
                  className="rounded border border-zinc-200 bg-zinc-50 px-2 py-0.5 text-xs text-zinc-700"
                >
                  {blockId}
                </code>
              ))}
            </div>
          </div>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2 border-t border-zinc-200 pt-4">
          {mode === 'studio' && (
            <AdminButton
              variant="primary"
              size="md"
              disabled={!allowInsert || busy}
              loading={busy}
              title={isCompatible && hasListBlock && !allowPageSections ? __("Contains core/list, which cannot be inserted here.") : undefined}
              data-testid="cloud-preview-insert-btn"
              onClick={() => onInsertCopy?.(item)}
            >
              {busy ? __("Importing…") : __("Insert a copy")}
            </AdminButton>
          )}
          {mode === 'admin' && (
            <>
              {savedPatternId !== null && onNavigateHash && (
                <AdminButton
                  variant="ghost"
                  size="sm"
                  disabled={busy}
                  onClick={() => onNavigateHash(`#/patterns/${savedPatternId}/edit`)}
                >
                  {__("Open pattern")}
                </AdminButton>
              )}
              <AdminButton
                variant="primary"
                size="md"
                disabled={!allowSaveAsPattern || busy}
                loading={busy}
                title={isCompatible && hasListBlock && canSavePattern ? __("Uses core/list, which cannot be saved as a reusable pattern.") : undefined}
                data-testid="cloud-preview-save-pattern-btn"
                onClick={() => onSavePattern?.(item)}
              >
                {__("Save to My Patterns")}
              </AdminButton>
              <AdminButton
                variant="secondary"
                size="md"
                disabled={!allowAction || busy}
                loading={busy}
                data-testid="cloud-preview-create-page-btn"
                onClick={() => onCreateDraftPage?.(item)}
              >
                {__("Create draft page")}
              </AdminButton>
            </>
          )}
          <AdminButton variant="ghost" size="md" disabled={busy} onClick={onClose}>
            {__("Close")}
          </AdminButton>
        </div>
      </div>
    </ModalDialog>
  );
}
