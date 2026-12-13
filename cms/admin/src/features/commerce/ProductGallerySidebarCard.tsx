import React, { useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { mediaThumbnailUrl } from '../../api/media.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { MediaPicker } from '../media/MediaPicker.tsx';

interface ProductGallerySidebarCardProps {
  galleryMediaIds: string[];
  csrfToken: string | null;
  disabled?: boolean;
  collapsed?: boolean;
  onToggleCollapse: () => void;
  onChange: (nextIds: string[]) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export const ProductGallerySidebarCard: React.FC<ProductGallerySidebarCardProps> = ({
  galleryMediaIds,
  csrfToken,
  disabled = false,
  collapsed = false,
  onToggleCollapse,
  onChange,
  onApiError,
}) => {
  const [pickerOpen, setPickerOpen] = useState(false);

  return (
    <section
      className="rounded-xl border border-zinc-200 bg-white p-4"
      data-testid="product-gallery-sidebar-card"
    >
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold text-zinc-900">
          {__('Product gallery ({{count}})', { count: galleryMediaIds.length })}
        </h3>
        <AdminButton
          variant="ghost"
          size="sm"
          aria-expanded={!collapsed}
          onClick={onToggleCollapse}
          className="text-zinc-500 hover:text-zinc-900"
        >
          {collapsed ? __('Expand') : __('Collapse')}
        </AdminButton>
      </div>

      {!collapsed && (
        <div className="mt-3 space-y-2.5">
          {galleryMediaIds.length > 0 && (
            <div className="grid grid-cols-3 gap-2">
              {galleryMediaIds.map((id, idx) => (
                <div
                  key={`${id}:${idx}`}
                  className="group relative aspect-square overflow-hidden rounded-lg border border-zinc-200 bg-zinc-50"
                >
                  <img
                    src={mediaThumbnailUrl(id)}
                    alt={__('Product media')}
                    className="h-full w-full object-cover"
                  />
                  {!disabled && (
                    <AdminButton
                      variant="ghost"
                      size="sm"
                      aria-label={__('Remove gallery image')}
                      onClick={() => onChange(galleryMediaIds.filter((_, i) => i !== idx))}
                      className="absolute top-1 right-1 !h-5 !w-5 !rounded border border-zinc-200 bg-white/95 !p-0 text-xs text-zinc-700 opacity-90 transition-opacity hover:border-rose-300 hover:bg-rose-50 hover:text-rose-700"
                    >
                      ×
                    </AdminButton>
                  )}
                </div>
              ))}
            </div>
          )}

          <AdminButton
            variant="secondary"
            size="sm"
            disabled={disabled || !csrfToken}
            onClick={() => setPickerOpen(true)}
            data-testid="product-gallery-select-btn"
            className="!h-auto w-full flex-col gap-1 rounded-lg border-dashed bg-zinc-50/70 px-3 py-4 text-zinc-600 hover:border-od-accent hover:bg-od-accent-soft/20 hover:text-od-accent"
          >
            <span>{__('+ Select gallery images')}</span>
          </AdminButton>
        </div>
      )}

      {pickerOpen && csrfToken && (
        <MediaPicker
          mode="gallery"
          selectedIds={galleryMediaIds}
          csrfToken={csrfToken}
          onApply={ids => {
            onChange(ids);
            setPickerOpen(false);
          }}
          onClose={() => setPickerOpen(false)}
          onError={onApiError}
        />
      )}
    </section>
  );
};
