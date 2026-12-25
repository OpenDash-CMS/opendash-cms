import React, { useEffect, useState } from 'react';
import {
  getAuthLoginSlots,
  type AdminLoginSlotItemView,
  type AdminLoginSlotMode,
  type AdminLoginSlotPosition,
} from '../../api/auth.ts';
import { AdminAlert, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function useAuthLoginSlots(mode: AdminLoginSlotMode): AdminLoginSlotItemView[] {
  const [items, setItems] = useState<AdminLoginSlotItemView[]>([]);

  useEffect(() => {
    const controller = new AbortController();
    void getAuthLoginSlots(mode, controller.signal)
      .then((res) => {
        if (!controller.signal.aborted) {
          setItems(Array.isArray(res.items) ? res.items : []);
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setItems([]);
        }
      });
    return () => controller.abort();
  }, [mode]);

  return items;
}

export interface LoginExtensionSlotsProps {
  items: AdminLoginSlotItemView[];
  position: AdminLoginSlotPosition;
  mode: AdminLoginSlotMode;
  onQuickFill?: (username: string, password?: string | null) => void;
}

async function copyPlainText(text: string): Promise<boolean> {
  try {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Clipboard access may be denied in non-secure contexts.
  }
  return false;
}

function linkButtonClass(variant: 'secondary' | 'ghost'): string {
  const base =
    'inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-md px-3 text-xs font-medium no-underline transition-colors ' +
    'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent';
  if (variant === 'secondary') {
    return `${base} border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-50 hover:text-zinc-950`;
  }
  return `${base} text-zinc-700 hover:bg-zinc-100 hover:text-zinc-950`;
}

export const LoginExtensionSlots: React.FC<LoginExtensionSlotsProps> = ({
  items,
  position,
  mode,
  onQuickFill,
}) => {
  const { __ } = useI18n();
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const matching = items.filter((item) => item.position === position);
  if (matching.length === 0) return null;

  const triggerCopy = async (key: string, value: string) => {
    const ok = await copyPlainText(value);
    if (ok) {
      setCopiedKey(key);
      window.setTimeout(() => {
        setCopiedKey((prev) => (prev === key ? null : prev));
      }, 1500);
    }
  };

  return (
    <div
      className={position === 'before_form' ? 'mb-4 flex flex-col gap-2.5' : 'mt-4 flex flex-col gap-2.5'}
      data-testid={`login-extension-slots-${position}`}
    >
      {matching.map((item, idx) => {
        const keyBase = `${item.owner_kind}-${item.owner_id}-${position}-${idx}`;
        if (item.kind === 'text') {
          return (
            <p key={keyBase} className="text-center text-xs text-zinc-600">
              {item.text}
            </p>
          );
        }
        if (item.kind === 'link_button') {
          const isExternal = Boolean(item.external_host);
          return (
            <a
              key={keyBase}
              href={item.href}
              target={isExternal ? '_blank' : undefined}
              rel={isExternal ? 'noopener noreferrer' : undefined}
              className={linkButtonClass(item.variant)}
            >
              <span>{item.label}</span>
              {item.external_host && (
                <span className="text-[11px] text-zinc-500">({item.external_host})</span>
              )}
            </a>
          );
        }
        return (
          <AdminAlert key={keyBase} tone={item.tone} className="space-y-2.5 text-left">
            {item.title && <div className="font-semibold text-zinc-900">{item.title}</div>}
            {item.message && <p className="text-xs leading-relaxed">{item.message}</p>}
            {item.credentials.length > 0 && (
              <div className="flex flex-col gap-2">
                {item.credentials.map((cred, cIdx) => {
                  const uKey = `${keyBase}-u-${cIdx}`;
                  const pKey = `${keyBase}-p-${cIdx}`;
                  return (
                    <div
                      key={`${keyBase}-cred-${cIdx}`}
                      className="rounded-md border border-zinc-200/80 bg-white/90 p-2.5 text-xs text-zinc-800"
                    >
                      <div className="mb-1.5 flex flex-wrap items-center justify-between gap-1.5">
                        <span className="font-semibold text-zinc-900">{cred.label}</span>
                        {cred.role_badge && <AdminBadge tone="neutral">{cred.role_badge}</AdminBadge>}
                      </div>
                      <div className="flex flex-wrap items-center gap-2 font-mono text-[11px] text-zinc-700">
                        <span data-testid={`login-slot-username-${cIdx}`}>{cred.username}</span>
                        {cred.password && (
                          <span data-testid={`login-slot-password-${cIdx}`}>/ {cred.password}</span>
                        )}
                      </div>
                      <div className="mt-2 flex flex-wrap gap-1.5">
                        {mode === 'login' && cred.allow_quick_fill && onQuickFill && (
                          <AdminButton
                            type="button"
                            size="sm"
                            variant="secondary"
                            data-testid={`login-slot-quickfill-${cIdx}`}
                            onClick={() => onQuickFill(cred.username, cred.password)}
                          >
                            {__("Fill credentials")}
                          </AdminButton>
                        )}
                        {cred.allow_copy && (
                          <AdminButton
                            type="button"
                            size="sm"
                            variant="ghost"
                            data-testid={`login-slot-copy-user-${cIdx}`}
                            onClick={() => void triggerCopy(uKey, cred.username)}
                          >
                            {copiedKey === uKey ? __("Copied") : __("Copy username")}
                          </AdminButton>
                        )}
                        {cred.allow_copy && cred.password && (
                          <AdminButton
                            type="button"
                            size="sm"
                            variant="ghost"
                            data-testid={`login-slot-copy-pass-${cIdx}`}
                            onClick={() => void triggerCopy(pKey, cred.password ?? '')}
                          >
                            {copiedKey === pKey ? __("Copied") : __("Copy password")}
                          </AdminButton>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
            {item.facts.length > 0 && (
              <dl className="grid grid-cols-1 gap-1.5 text-xs">
                {item.facts.map((fact, fIdx) => {
                  const fKey = `${keyBase}-f-${fIdx}`;
                  return (
                    <div key={fKey} className="flex flex-wrap items-center justify-between gap-2">
                      <dt className="font-medium text-zinc-700">{fact.label}:</dt>
                      <dd className="flex items-center gap-1.5 font-mono text-[11px] text-zinc-900">
                        <span>{fact.value}</span>
                        {fact.copyable && (
                          <AdminButton
                            type="button"
                            size="sm"
                            variant="ghost"
                            onClick={() => void triggerCopy(fKey, fact.value)}
                          >
                            {copiedKey === fKey ? __("Copied") : __("Copy")}
                          </AdminButton>
                        )}
                      </dd>
                    </div>
                  );
                })}
              </dl>
            )}
            {item.link && (
              <div>
                <a
                  href={item.link.href}
                  target={item.external_host ? '_blank' : undefined}
                  rel={item.external_host ? 'noopener noreferrer' : undefined}
                  className="text-xs font-medium text-od-accent underline underline-offset-2"
                >
                  {item.link.label}
                  {item.external_host ? ` (${item.external_host})` : ''}
                </a>
              </div>
            )}
          </AdminAlert>
        );
      })}
    </div>
  );
};
