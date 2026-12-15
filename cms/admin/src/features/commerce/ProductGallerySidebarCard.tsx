import React, { useRef, useState } from 'react';
import { __ } from '../../i18n/index.tsx';
import { GalleryGrid } from '../../fields/controls/GalleryControl.tsx';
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
  const trigger = useRef<HTMLButtonElement>(null);
  const close = () => {
    setPickerOpen(false);
    requestAnimationFrame(() => trigger.current?.focus());
  };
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
          <GalleryGrid ids={galleryMediaIds} disabled={disabled || !csrfToken} onChange={onChange}
            trigger={trigger} removeLabel={__('Remove gallery image')} />

          <AdminButton
            ref={trigger}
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
            close();
          }}
          onClose={close}
          onError={onApiError}
        />
      )}
    </section>
  );
};
