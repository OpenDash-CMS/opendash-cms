import React, { useEffect, useRef, useState } from 'react';
import type { UserSummary } from '../../api/auth.ts';
import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export interface UserRowActionsMenuProps {
  person: UserSummary;
  isCurrentUser: boolean;
  disabled: boolean;
  canMutate: boolean;
  onChangePassword: () => void;
  onSessions: () => void;
  onReset2fa: () => void;
  onDelete: () => void;
}

export const UserRowActionsMenu: React.FC<UserRowActionsMenuProps> = ({
  person,
  isCurrentUser,
  disabled,
  canMutate,
  onChangePassword,
  onSessions,
  onReset2fa,
  onDelete,
}) => {
  const { __ } = useI18n();
  const [open, setOpen] = useState(false);
  const [coords, setCoords] = useState<{ top: number; right: number }>({ top: 0, right: 0 });
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const updatePosition = () => {
      const rect = triggerRef.current?.getBoundingClientRect();
      if (!rect) return;
      const spaceBelow = window.innerHeight - rect.bottom;
      const estimatedHeight = 160;
      const top = spaceBelow < estimatedHeight && rect.top > estimatedHeight
        ? Math.max(8, rect.top - estimatedHeight - 4)
        : Math.min(window.innerHeight - 16, rect.bottom + 4);
      const right = Math.max(8, window.innerWidth - rect.right);
      setCoords({ top, right });
    };
    updatePosition();

    const handlePointerDown = (event: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    const handleScrollOrResize = () => setOpen(false);

    document.addEventListener('mousedown', handlePointerDown);
    document.addEventListener('keydown', handleKeyDown);
    window.addEventListener('resize', handleScrollOrResize);
    window.addEventListener('scroll', handleScrollOrResize, true);
    return () => {
      document.removeEventListener('mousedown', handlePointerDown);
      document.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('resize', handleScrollOrResize);
      window.removeEventListener('scroll', handleScrollOrResize, true);
    };
  }, [open]);

  const itemClass =
    'flex w-full items-center px-3 py-1.5 text-left text-xs font-medium text-zinc-700 hover:bg-zinc-100 hover:text-zinc-950 focus-visible:outline-2 focus-visible:outline-od-accent disabled:pointer-events-none disabled:opacity-45';

  return (
    <div ref={containerRef} className="relative inline-block">
      <AdminButton
        ref={triggerRef}
        variant="secondary"
        size="sm"
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={__('More actions for {{username}}', { username: person.username })}
        data-testid={`user-actions-menu-${person.id}`}
        onClick={() => setOpen(v => !v)}
      >
        ⋯
      </AdminButton>
      {open && (
        <div
          role="menu"
          aria-label={__('Account actions')}
          style={{ position: 'fixed', top: `${coords.top}px`, right: `${coords.right}px` }}
          className="z-50 min-w-[11rem] rounded-lg border border-zinc-200 bg-white py-1 shadow-xl"
        >
          <button
            type="button"
            role="menuitem"
            className={itemClass}
            disabled={!canMutate}
            aria-label={__('Change password for {{username}}', { username: person.username })}
            onClick={() => { setOpen(false); onChangePassword(); }}
          >
            {__('Change password')}
          </button>
          <button
            type="button"
            role="menuitem"
            className={itemClass}
            data-testid="user-sessions-button"
            aria-label={__('Sessions for {{username}}', { username: person.username })}
            onClick={() => { setOpen(false); onSessions(); }}
          >
            {__('Sessions')}
          </button>
          {person.totp_enabled && !isCurrentUser && (
            <button
              type="button"
              role="menuitem"
              className={itemClass}
              data-testid="user-reset-2fa-button"
              disabled={!canMutate}
              aria-label={__('Reset 2FA for {{username}}', { username: person.username })}
              onClick={() => { setOpen(false); onReset2fa(); }}
            >
              {__('Reset 2FA')}
            </button>
          )}
          <div className="my-1 border-t border-zinc-100" role="separator" />
          <button
            type="button"
            role="menuitem"
            className="flex w-full items-center px-3 py-1.5 text-left text-xs font-medium text-rose-700 hover:bg-rose-50 focus-visible:outline-2 focus-visible:outline-od-accent disabled:pointer-events-none disabled:opacity-45"
            disabled={!canMutate}
            aria-label={__('Delete account {{username}}', { username: person.username })}
            onClick={() => { setOpen(false); onDelete(); }}
          >
            {__('Delete')}
          </button>
        </div>
      )}
    </div>
  );
};
