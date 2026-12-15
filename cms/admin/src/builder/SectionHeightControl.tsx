import React, { useEffect, useState } from 'react';
import { __ } from '../i18n/index.tsx';
import type { BuilderViewport } from './document.ts';
import {
  type SectionHeightMode,
  buildSectionHeightTransition,
  inferSectionHeightMode,
  patchResponsiveMinHeight,
  readResponsiveMinHeight,
} from './layoutFieldPolicy.ts';

interface Props {
  nodeId: string;
  props: Record<string, unknown>;
  viewport: BuilderViewport;
  disabled?: boolean;
  onChange: (nextProps: Record<string, unknown>) => void;
}

export const SectionHeightControl: React.FC<Props> = ({
  nodeId,
  props,
  viewport,
  disabled = false,
  onChange,
}) => {
  const effectiveMode = inferSectionHeightMode(props);
  const [pendingMinMode, setPendingMinMode] = useState(false);
  const [draftPx, setDraftPx] = useState('');
  const [draftError, setDraftError] = useState<string | null>(null);
  const minInfo = readResponsiveMinHeight(props.min_height, viewport);

  useEffect(() => {
    setPendingMinMode(false);
    setDraftError(null);
    setDraftPx(minInfo.explicit !== undefined ? String(minInfo.explicit) : minInfo.effective !== undefined ? String(minInfo.effective) : '');
  }, [nodeId, viewport, effectiveMode, minInfo.explicit, minInfo.effective]);

  const activeMode: SectionHeightMode = pendingMinMode ? 'min' : effectiveMode;

  const commitMinPx = (raw: string): boolean => {
    const parsed = Number(raw.trim());
    if (!raw.trim() || !Number.isFinite(parsed) || parsed <= 0) {
      setDraftError(__("Enter a height greater than 0 px."));
      return false;
    }
    const patched = patchResponsiveMinHeight(props.min_height, viewport, parsed);
    const next = buildSectionHeightTransition(props, 'min', patched);
    if (!next) {
      setDraftError(__("Enter a height greater than 0 px."));
      return false;
    }
    setDraftError(null);
    setPendingMinMode(false);
    onChange(next);
    return true;
  };

  const selectMode = (mode: SectionHeightMode): void => {
    if (disabled) return;
    setDraftError(null);
    if (mode === 'auto') {
      setPendingMinMode(false);
      const next = buildSectionHeightTransition(props, 'auto');
      if (next) onChange(next);
      return;
    }
    if (mode === 'full') {
      setPendingMinMode(false);
      const next = buildSectionHeightTransition(props, 'full');
      if (next) onChange(next);
      return;
    }
    const existing = buildSectionHeightTransition(props, 'min');
    if (existing) {
      setPendingMinMode(false);
      onChange(existing);
    } else {
      setPendingMinMode(true);
      setDraftPx('320');
    }
  };

  const modeLabels: Array<{ id: SectionHeightMode; text: string }> = [
    { id: 'auto', text: __("Auto") },
    { id: 'min', text: __("Minimum") },
    { id: 'full', text: __("Full screen") },
  ];

  const sourceLabel = minInfo.inheritedFrom === 'tablet'
    ? __("Tablet")
    : minInfo.inheritedFrom === 'desktop'
      ? __("Desktop")
      : null;

  return (
    <div className="space-y-2" data-testid="studio-section-height-control">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-medium text-zinc-800">{__("Height")}</span>
        {viewport !== 'desktop' && activeMode === 'min' && minInfo.explicit !== undefined && (
          <button
            type="button"
            disabled={disabled}
            onClick={() => {
              const patched = patchResponsiveMinHeight(props.min_height, viewport, undefined);
              if (patched === undefined) {
                const autoNext = buildSectionHeightTransition(props, 'auto');
                if (autoNext) onChange(autoNext);
              } else {
                const next = buildSectionHeightTransition(props, 'min', patched);
                if (next) onChange(next);
              }
            }}
            className="text-[11px] font-medium text-zinc-600 underline hover:text-zinc-900 disabled:opacity-50"
          >
            {__("Reset")}
          </button>
        )}
      </div>

      <div className="grid grid-cols-3 gap-1 rounded border border-zinc-200 bg-zinc-100 p-0.5" role="group" aria-label={__("Height")}>
        {modeLabels.map(opt => {
          const pressed = activeMode === opt.id;
          return (
            <button
              key={opt.id}
              type="button"
              disabled={disabled}
              aria-pressed={pressed}
              data-height-mode={opt.id}
              onClick={() => selectMode(opt.id)}
              className={
                'rounded px-2 py-1 text-center text-[11px] font-medium transition-colors '
                + (pressed ? 'bg-white font-semibold text-zinc-950 ring-1 ring-zinc-200' : 'text-zinc-600 hover:text-zinc-950')
              }
            >
              {opt.text}
            </button>
          );
        })}
      </div>

      {activeMode === 'min' && (
        <div className="space-y-1.5 pt-0.5">
          <label className="block space-y-1 text-[11px]">
            <span className="font-medium text-zinc-700">{__("Minimum height (px)")}</span>
            <div className="flex items-center gap-1.5">
              <input
                type="number"
                min={1}
                max={960}
                step={8}
                disabled={disabled}
                value={draftPx}
                placeholder={minInfo.effective !== undefined ? String(minInfo.effective) : '320'}
                aria-label={__("Minimum height (px)")}
                onChange={e => {
                  setDraftPx(e.target.value);
                  if (draftError) setDraftError(null);
                }}
                onKeyDown={e => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    commitMinPx(draftPx);
                  } else if (e.key === 'Escape' && pendingMinMode) {
                    setPendingMinMode(false);
                    setDraftError(null);
                  }
                }}
                onBlur={() => {
                  if (!pendingMinMode && draftPx.trim()) {
                    const num = Number(draftPx.trim());
                    if (Number.isFinite(num) && num > 0 && num !== minInfo.explicit) {
                      commitMinPx(draftPx);
                    }
                  }
                }}
                className="h-8 min-w-0 flex-1 rounded border border-zinc-300 bg-white px-2 font-mono text-xs text-zinc-900 tabular-nums focus-visible:outline-2 focus-visible:outline-od-accent"
              />
              <button
                type="button"
                disabled={disabled}
                onClick={() => commitMinPx(draftPx)}
                className="h-8 shrink-0 rounded bg-od-accent px-2.5 text-[11px] font-medium text-white hover:opacity-90 disabled:opacity-50"
              >
                {__("Apply")}
              </button>
              {pendingMinMode && (
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => { setPendingMinMode(false); setDraftError(null); }}
                  className="h-8 shrink-0 rounded border border-zinc-300 bg-white px-2 text-[11px] text-zinc-700 hover:bg-zinc-50"
                >
                  {__("Cancel")}
                </button>
              )}
            </div>
          </label>
          {sourceLabel && minInfo.effective !== undefined && (
            <p className="text-[11px] text-zinc-500">
              {__("Inherited from {{value1}}", { value1: `${sourceLabel} (${minInfo.effective} px)` })}
            </p>
          )}
          {draftError && (
            <p className="text-[11px] text-rose-700" role="alert">{draftError}</p>
          )}
        </div>
      )}
    </div>
  );
};
