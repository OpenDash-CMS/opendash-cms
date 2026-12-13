import React, { useEffect, useState } from 'react';
import { AdminButton } from './AdminPrimitives.tsx';
import { formatNumber } from '../i18n/format.ts';
import { __ } from '../i18n/index.tsx';

export function parsePageJumpTarget(
  rawValue: string,
  currentPage: number,
  totalPages: number,
): number | null {
  const safeTotal = Math.max(1, Math.floor(totalPages));
  const trimmed = rawValue.trim();
  if (!trimmed || !/^\d+$/.test(trimmed)) return null;
  const parsed = Number.parseInt(trimmed, 10);
  if (!Number.isFinite(parsed)) return null;
  const clamped = Math.max(1, Math.min(safeTotal, parsed));
  return clamped === currentPage ? null : clamped;
}

export interface AdminPageJumpProps {
  currentPage: number;
  totalPages: number;
  disabled?: boolean;
  prevDisabled?: boolean;
  nextDisabled?: boolean;
  prevLabel?: string;
  nextLabel?: string;
  inputTestId?: string;
  onPageChange: (targetPage: number) => void;
}

export const AdminPageJump: React.FC<AdminPageJumpProps> = ({
  currentPage,
  totalPages,
  disabled = false,
  prevDisabled,
  nextDisabled,
  prevLabel,
  nextLabel,
  inputTestId = 'pagination-page-input',
  onPageChange,
}) => {
  const safeTotal = Math.max(1, Math.floor(totalPages));
  const safeCurrent = Math.max(1, Math.min(safeTotal, Math.floor(currentPage)));
  const [draftPage, setDraftPage] = useState(() => String(safeCurrent));

  useEffect(() => {
    setDraftPage(String(safeCurrent));
  }, [safeCurrent]);

  const commitJump = () => {
    const target = parsePageJumpTarget(draftPage, safeCurrent, safeTotal);
    setDraftPage(String(target ?? safeCurrent));
    if (target !== null && !disabled) {
      onPageChange(target);
    }
  };

  const isPrevDisabled = prevDisabled ?? (disabled || safeCurrent <= 1);
  const isNextDisabled = nextDisabled ?? (disabled || safeCurrent >= safeTotal);

  return (
    <div className="flex flex-wrap items-center gap-2">
      <AdminButton
        variant="secondary"
        size="sm"
        disabled={isPrevDisabled}
        onClick={() => onPageChange(Math.max(1, safeCurrent - 1))}
      >
        {prevLabel ?? __('Previous')}
      </AdminButton>
      <div className="flex items-center gap-1.5 tabular-nums text-zinc-700">
        <span>{__('Page')}</span>
        <input
          type="number"
          inputMode="numeric"
          min={1}
          max={safeTotal}
          value={draftPage}
          disabled={disabled}
          aria-label={__('Go to page')}
          data-testid={inputTestId}
          onChange={(event) => setDraftPage(event.target.value)}
          onBlur={commitJump}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              commitJump();
            } else if (event.key === 'Escape') {
              event.preventDefault();
              setDraftPage(String(safeCurrent));
            }
          }}
          className="h-8 w-16 rounded-md border border-zinc-300 bg-white px-2 text-center text-xs tabular-nums text-zinc-900 focus:border-od-accent focus:outline-none focus-visible:outline-2 focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:opacity-60"
        />
        <span>/ {formatNumber(safeTotal)}</span>
      </div>
      <AdminButton
        variant="secondary"
        size="sm"
        disabled={isNextDisabled}
        onClick={() => onPageChange(Math.min(safeTotal, safeCurrent + 1))}
      >
        {nextLabel ?? __('Next')}
      </AdminButton>
    </div>
  );
};
