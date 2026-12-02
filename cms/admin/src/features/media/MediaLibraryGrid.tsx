import { useI18n } from '../../i18n/index.tsx';
import { formatNumber } from '../../i18n/format.ts';
import { mediaThumbnailUrl, type MediaAsset } from '../../api/media.ts';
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
  return <ul className="od-media-grid" aria-label={__('Files loaded on this page')}>
    {p.assets.map(asset => <li key={asset.id} className="od-media-tile">
      <button type="button" data-media-id={asset.id}
        className={'od-media-card ' + (p.checked.includes(asset.id) || p.selectedId === asset.id ? 'od-media-card-selected' : '')}
        onClick={() => p.onOpen(asset.id)} aria-pressed={p.selectedId === asset.id} disabled={p.disabled}
        aria-label={__('View {{value1}} details: {{value2}}', { value1: asset.kind === 'video' ? __('video') : __('image'), value2: asset.filename })}>
        <span className="od-media-thumb">{asset.kind === 'video'
          ? <span className="od-media-video-placeholder">▶ MP4 · {formatNumber((asset.duration_ms ?? 0) / 1000, { maximumFractionDigits: 1 })}s</span>
          : <img src={mediaThumbnailUrl(asset.id, asset.version)} alt="" width={asset.thumb_width ?? undefined} height={asset.thumb_height ?? undefined} loading="lazy" />}
        </span>
        <span className="od-media-card-body"><strong title={asset.filename}>{asset.filename}</strong>
          <small>{asset.width} × {asset.height} · {formatMediaBytes(asset.byte_size)}</small></span>
      </button>
      {p.isAdmin && <label className="od-media-tile-check">
        <input type="checkbox" aria-label={__('Select {{name}}', { name: asset.filename })}
          disabled={p.disabled} checked={p.checked.includes(asset.id)} onChange={event => p.onCheck(asset.id, event.target.checked)} />
      </label>}
    </li>)}
  </ul>;
}
