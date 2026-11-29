import React, { useEffect } from 'react';
import { useI18n } from '../i18n/index.tsx';

export type ToastTone = 'success' | 'info' | 'warning' | 'error';

export interface ToastBannerProps {
  id?: string;
  message: string;
  tone?: ToastTone;
  floating?: boolean;
  autoHideMs?: number | null;
  action?: React.ReactNode;
  onDismiss?: () => void;
  className?: string;
}

const TONE_STYLES: Record<ToastTone, string> = {
  success: 'border-emerald-200 bg-emerald-50 text-emerald-900',
  info: 'border-blue-200 bg-blue-50 text-blue-900',
  warning: 'border-amber-200 bg-amber-50 text-amber-900',
  error: 'border-rose-200 bg-rose-50 text-rose-800',
};

const DISMISS_BTN_STYLES: Record<ToastTone, string> = {
  success: 'text-emerald-700 hover:bg-emerald-100',
  info: 'text-blue-700 hover:bg-blue-100',
  warning: 'text-amber-700 hover:bg-amber-100',
  error: 'text-rose-700 hover:bg-rose-100',
};

export const ToastBanner: React.FC<ToastBannerProps> = ({
  id,
  message,
  tone = 'info',
  floating = false,
  autoHideMs,
  action,
  onDismiss,
  className = '',
}) => {
  const { __ } = useI18n();
  const effectiveAutoHide =
    autoHideMs === undefined ? (tone === 'error' ? null : 5000) : autoHideMs;

  useEffect(() => {
    if (!message || !onDismiss || effectiveAutoHide === null || effectiveAutoHide <= 0) {
      return;
    }
    const timer = window.setTimeout(() => onDismiss(), effectiveAutoHide);
    return () => window.clearTimeout(timer);
  }, [message, tone, effectiveAutoHide, onDismiss]);

  if (!message) return null;

  const isAlert = tone === 'error';
  const positionClass = floating
    ? 'fixed bottom-5 right-5 z-50 w-[min(24rem,calc(100vw-2rem))] shadow-lg'
    : 'mt-3 w-full';
  const legacyStateClass = isAlert ? 'error' : tone === 'success' ? 'success' : '';

  return (
    <div
      id={id}
      role={isAlert ? 'alert' : 'status'}
      aria-live={isAlert ? 'assertive' : 'polite'}
      className={`${legacyStateClass} ${positionClass} flex items-start justify-between gap-2.5 rounded-lg border px-3 py-2 text-xs font-medium ${TONE_STYLES[tone]} ${className}`.trim()}
    >
      <span className="min-w-0 flex-1 break-words leading-relaxed">{message}</span>
      <span className="flex shrink-0 items-center gap-2">
        {action}
        {onDismiss && (
          <button
            type="button"
            onClick={onDismiss}
            aria-label={__("Dismiss notification")}
            className={`inline-flex h-5 w-5 items-center justify-center rounded text-sm leading-none transition-colors ${DISMISS_BTN_STYLES[tone]}`}
          >
            ×
          </button>
        )}
      </span>
    </div>
  );
};
