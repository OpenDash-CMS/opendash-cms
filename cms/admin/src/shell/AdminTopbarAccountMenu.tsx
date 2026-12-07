import React, { useEffect, useRef, useState } from 'react';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { useI18n } from '../i18n/index.tsx';
import type { AuthUser } from '../types.ts';
import { isPlainLeftClick } from './router.ts';

interface AdminTopbarAccountMenuProps {
  user: AuthUser;
  profileHref: string;
  isProfileActive: boolean;
  isProcessing: boolean;
  onNavigateProfile?: () => void;
  onLogout: () => void;
}

export const AdminTopbarAccountMenu: React.FC<AdminTopbarAccountMenuProps> = ({
  user,
  profileHref,
  isProfileActive,
  isProcessing,
  onNavigateProfile,
  onLogout,
}) => {
  const { __ } = useI18n();
  const [menuOpen, setMenuOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMenuOpen(false);
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [menuOpen]);

  const roleLabel = user.role === 'admin' ? __("Admin") : __("Editor");
  const initial = (user.username.trim().charAt(0) || 'U').toUpperCase();

  return (
    <div id="user-panel" ref={containerRef} className="relative flex items-center gap-2.5">
      <a
        id="user-info"
        href={profileHref}
        data-testid="topbar-profile-link"
        aria-current={isProfileActive ? 'page' : undefined}
        title={__("My profile")}
        onClick={event => {
          if (onNavigateProfile && isPlainLeftClick(event)) {
            event.preventDefault();
            onNavigateProfile();
          }
        }}
        className={
          'od-topbar-profile rounded-md px-2 py-1 text-xs font-medium no-underline transition-colors ' +
          (isProfileActive ? 'bg-od-accent-soft font-semibold text-od-accent' : 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-950')
        }
      >
        <span>{user.username}</span>{' '}
        <span className="text-zinc-400">({roleLabel})</span>
      </a>
      <AdminButton
        id="auth-logout"
        variant="secondary"
        size="sm"
        className="hidden min-[720px]:inline-flex"
        onClick={onLogout}
        disabled={isProcessing}
      >
        {__("Sign out")}
      </AdminButton>

      <AdminButton
        type="button"
        variant="secondary"
        size="sm"
        data-testid="topbar-account-menu-trigger"
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        aria-label={__("Account menu")}
        className="inline-flex h-9 items-center gap-1.5 px-2 min-[720px]:hidden"
        onClick={() => setMenuOpen(prev => !prev)}
      >
        <span className="flex h-5 w-5 items-center justify-center rounded-full bg-zinc-200 text-[11px] font-bold text-zinc-700" aria-hidden="true">
          {initial}
        </span>
        <span aria-hidden="true" className="text-[10px] text-zinc-500">▾</span>
      </AdminButton>

      {menuOpen && (
        <div
          role="menu"
          data-testid="topbar-account-menu"
          aria-label={__("Account menu")}
          className="absolute right-0 top-full z-50 mt-2 w-52 rounded-xl border border-zinc-200 bg-white p-1.5 shadow-lg min-[720px]:hidden"
        >
          <div className="border-b border-zinc-100 px-2.5 py-2">
            <div className="truncate text-xs font-semibold text-zinc-950">{user.username}</div>
            <div className="text-[11px] text-zinc-500">{roleLabel}</div>
          </div>
          <a
            href={profileHref}
            role="menuitem"
            onClick={event => {
              setMenuOpen(false);
              if (onNavigateProfile && isPlainLeftClick(event)) {
                event.preventDefault();
                onNavigateProfile();
              }
            }}
            className="mt-1 flex min-h-[38px] items-center rounded-lg px-2.5 py-1.5 text-xs font-medium text-zinc-700 no-underline hover:bg-zinc-100 hover:text-zinc-950"
          >
            {__("My profile")}
          </a>
          <button
            type="button"
            role="menuitem"
            data-testid="mobile-auth-logout"
            disabled={isProcessing}
            onClick={() => {
              setMenuOpen(false);
              onLogout();
            }}
            className="flex min-h-[38px] w-full items-center rounded-lg px-2.5 py-1.5 text-left text-xs font-medium text-rose-700 hover:bg-rose-50 disabled:opacity-50"
          >
            {__("Sign out")}
          </button>
        </div>
      )}
    </div>
  );
};
