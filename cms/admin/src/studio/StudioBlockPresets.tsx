import { useEffect, useRef } from 'react';
import { useI18n } from '../i18n/index.tsx';
import { metadataLabel } from '../i18n/metadata.ts';
import type { BlockCatalogItemDto, BlockPresetSpec } from '../types.ts';
import type { BlockChoiceEvaluation, InsertionChoiceEvaluator } from './blockInsertionChoices.ts';
import { StudioBlockWireframe } from './StudioBlockWireframe.tsx';

export interface PresetPreviewDescription {
  kind: 'row' | 'generic';
  mode: 'equal' | 'grid_12' | null;
  tracks: number[];
  ratioText: string;
}

export function describePresetPreview(blockId: string, preset: BlockPresetSpec): PresetPreviewDescription {
  if (blockId !== 'core/row') {
    return { kind: 'generic', mode: null, tracks: [], ratioText: '' };
  }
  const rawMode = typeof preset.props?.layout_mode === 'string' ? preset.props.layout_mode.trim() : '';
  const childCount = preset.children?.length ?? 0;
  const colsProp = typeof preset.props?.columns === 'number' && Number.isFinite(preset.props.columns)
    ? Math.max(1, Math.min(6, Math.round(preset.props.columns)))
    : 0;
  const isGrid12 = rawMode === 'grid_12';

  if (isGrid12) {
    const count = Math.max(1, childCount || 2);
    const defaultSpan = Math.max(1, Math.floor(12 / count));
    const tracks = (preset.children ?? []).map(child => {
      const spanVal = child.props?.span;
      if (typeof spanVal === 'number' && Number.isFinite(spanVal)) return Math.max(1, Math.min(12, spanVal));
      if (spanVal && typeof spanVal === 'object' && !Array.isArray(spanVal)) {
        const d = (spanVal as Record<string, unknown>).desktop;
        if (typeof d === 'number' && Number.isFinite(d)) return Math.max(1, Math.min(12, d));
      }
      return defaultSpan;
    });
    const finalTracks = tracks.length > 0 ? tracks : Array.from({ length: count }, () => defaultSpan);
    return {
      kind: 'row',
      mode: 'grid_12',
      tracks: finalTracks,
      ratioText: finalTracks.join(' / '),
    };
  }

  const equalCount = Math.max(1, colsProp || childCount || 1);
  return {
    kind: 'row',
    mode: 'equal',
    tracks: Array.from({ length: equalCount }, () => 1),
    ratioText: String(equalCount),
  };
}

function RowTrackDiagram({ tracks, mode }: { tracks: number[]; mode: 'equal' | 'grid_12' }) {
  const totalWidth = 116;
  const gap = 3;
  const startX = 2;
  const usable = totalWidth - gap * Math.max(0, tracks.length - 1);
  const weightSum = mode === 'grid_12'
    ? Math.max(12, tracks.reduce((a, b) => a + b, 0))
    : Math.max(1, tracks.reduce((a, b) => a + b, 0));

  let cursor = startX;
  const rects = tracks.map((weight, idx) => {
    const w = Math.max(6, (usable * weight) / weightSum);
    const x = cursor;
    cursor += w + gap;
    return { x, w, idx };
  });

  return (
    <svg
      viewBox="0 0 120 26"
      className="h-7 w-full rounded border border-slate-200 bg-slate-50 text-sky-500/80"
      aria-hidden="true"
    >
      {rects.map(r => (
        <rect
          key={r.idx}
          x={r.x}
          y={4}
          width={r.w}
          height={18}
          rx={2}
          fill={mode === 'grid_12' ? 'currentColor' : 'none'}
          fillOpacity={mode === 'grid_12' ? 0.2 : undefined}
          stroke="currentColor"
          strokeWidth={1.25}
        />
      ))}
    </svg>
  );
}

interface StudioBlockPresetsProps {
  item: BlockCatalogItemDto;
  parentId: string | null;
  disabled?: boolean;
  choice: BlockChoiceEvaluation;
  evaluator: InsertionChoiceEvaluator;
  onBack: () => void;
  onInsertBlock: (parentId: string | null, blockId: string, presetKey?: string) => void;
}

export function StudioBlockPresets({
  item,
  parentId,
  disabled = false,
  choice,
  evaluator,
  onBack,
  onInsertBlock,
}: StudioBlockPresetsProps) {
  const { __ } = useI18n();
  const backBtnRef = useRef<HTMLButtonElement | null>(null);
  const presets = item.schema.presets ?? [];

  useEffect(() => {
    backBtnRef.current?.focus();
  }, [item.block_id]);

  return (
    <section
      className="min-w-0 bg-white"
      data-testid="studio-block-presets"
      aria-label={metadataLabel(item.schema, 'title', item.schema.title)}
      onKeyDown={e => {
        if (e.key === 'Escape') {
          e.preventDefault();
          onBack();
        }
      }}
    >
      <div className="sticky top-0 z-10 flex items-center justify-between gap-2 border-b border-zinc-200 bg-white/95 px-3 py-2 backdrop-blur-xs">
        <button
          ref={backBtnRef}
          type="button"
          data-testid="studio-presets-back"
          onClick={onBack}
          className="inline-flex items-center gap-1 rounded border border-zinc-200 bg-white px-2 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-od-accent"
        >
          {__("Back")}
        </button>
        <span className="min-w-0 truncate text-xs font-semibold text-zinc-900">
          {metadataLabel(item.schema, 'title', item.schema.title)}
        </span>
        <button
          type="button"
          data-testid="studio-presets-insert-default"
          disabled={disabled || choice.defaultBlockedReason !== null}
          title={choice.defaultBlockedReason ?? item.block_id}
          onClick={() => onInsertBlock(parentId, item.block_id)}
          className="shrink-0 rounded bg-od-accent px-2 py-1 text-[11px] font-medium text-white hover:opacity-90 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-45"
        >
          {__("Insert default")}
        </button>
      </div>

      <div className="divide-y divide-zinc-200 border-b border-zinc-200">
        {presets.map(preset => {
          const presetBlocked = evaluator.evaluateCandidate(item.schema, preset.key);
          const preview = describePresetPreview(item.block_id, preset);
          const wfKind = item.block_id + ' ' + preset.key;
          const modeLabel = preview.mode === 'grid_12'
            ? __("12-Column Grid")
            : preview.mode === 'equal'
              ? __("Equal columns")
              : null;
          return (
            <button
              key={`${item.block_id}:${preset.key}`}
              type="button"
              disabled={disabled || !!presetBlocked}
              title={presetBlocked ?? metadataLabel(preset, 'title', preset.title)}
              onClick={() => onInsertBlock(parentId, item.block_id, preset.key)}
              data-preset-key={preset.key}
              data-row-mode={preview.mode ?? undefined}
              className="flex w-full min-w-0 flex-col gap-1.5 bg-white px-3 py-2.5 text-left transition-colors hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-od-accent disabled:cursor-not-allowed disabled:opacity-50"
            >
              {preview.kind === 'row' && preview.mode ? (
                <RowTrackDiagram tracks={preview.tracks} mode={preview.mode} />
              ) : (
                <StudioBlockWireframe kind={wfKind} />
              )}
              <div className="flex w-full items-center justify-between gap-2">
                <span className="min-w-0 truncate text-xs font-semibold text-zinc-800">
                  {metadataLabel(preset, 'title', preset.title)}
                </span>
                {modeLabel && (
                  <span className="shrink-0 text-[10px] font-medium text-zinc-500">
                    {modeLabel}
                    {preview.mode === 'grid_12' && preview.ratioText ? ' · ' + preview.ratioText : ''}
                  </span>
                )}
              </div>
              {presetBlocked && (
                <span className="text-[11px] text-rose-600">{presetBlocked}</span>
              )}
            </button>
          );
        })}
      </div>
    </section>
  );
}
