import { mediaThumbnailUrl, type MediaAsset } from '../../api/media.ts';
import { ADMIN_CHECKBOX_CLASS, AdminButton } from '../../components/AdminPrimitives.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { useI18n } from '../../i18n/index.tsx';
import { formatMediaBytes } from './library/format.ts';

interface Props {
  assets: MediaAsset[];
  checked: readonly string[];
  selectedId: string | null;
  isAdmin: boolean;
  disabled: boolean;
  onCheck: (id: string, checked: boolean) => void;
  onOpen: (id: string) => void;
}

export function MediaLibraryGrid(p: Props) {
  const { __ } = useI18n();
  return (
    <ul className="od-media-grid" aria-label={__('Files loaded on this page')}>
      {p.assets.map((asset) => {
        const isChecked = p.checked.includes(asset.id);
        const isInspected = p.selectedId === asset.id;
        return (
          <li key={asset.id} className="od-media-tile">
            <AdminButton
              variant="ghost" data-media-id={asset.id} data-media-checked={isChecked ? 'true' : undefined}
              data-media-inspected={isInspected ? 'true' : undefined}
              className={`!flex !h-full !w-full !flex-col !items-stretch !justify-start !gap-0 !whitespace-normal !p-0 !text-left od-media-card ${
                isChecked ? '!border-od-accent !bg-od-accent-soft/70' : ''
              } ${isInspected ? 'ring-2 ring-od-accent ring-offset-2' : ''}`}
              onClick={() => p.onOpen(asset.id)} aria-pressed={isInspected} disabled={p.disabled}
              aria-label={__('View {{value1}} details: {{value2}}', { value1: asset.kind === 'video' ? __('video') : __('image'), value2: asset.filename })}
            >
              <span className="od-media-thumb">
                {asset.kind === 'video' ? (
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-zinc-200 bg-zinc-100 px-2.5 py-1 text-xs font-semibold text-zinc-800">
                    ▶ MP4 · {formatNumber((asset.duration_ms ?? 0) / 1000, { maximumFractionDigits: 1 })}s
                  </span>
                ) : (
                  <img src={mediaThumbnailUrl(asset.id, asset.version)} alt="" width={asset.thumb_width ?? undefined} height={asset.thumb_height ?? undefined} loading="lazy" />
                )}
              </span>
              <span className="od-media-card-body">
                <strong title={asset.filename}>{asset.filename}</strong>
                <small>{asset.width} × {asset.height} · {formatMediaBytes(asset.byte_size)}</small>
              </span>
            </AdminButton>
            {p.isAdmin && (
              <label className="od-media-tile-check">
                <input type="checkbox" className={ADMIN_CHECKBOX_CLASS} aria-label={__('Select {{name}}', { name: asset.filename })}
                  disabled={p.disabled} checked={isChecked} onChange={(event) => p.onCheck(asset.id, event.target.checked)} />
              </label>
            )}
          </li>
        );
      })}
    </ul>
  );
}
