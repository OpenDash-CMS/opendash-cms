import React, { useCallback, useEffect, useState } from 'react';
import { AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { ThemeFunctionsSection } from './ThemeFunctionsSection.tsx';
import { StoreStyles } from './StoreStyles.tsx';
import { ThemeOptionsForm } from './ThemeOptionsForm.tsx';

export interface ThemeOptionsAndFunctionsTabProps {
  guard: import('../../shell/useAdminDirtyNavigation.ts').ThemeGuard;
  owner: string;
  admin: boolean;
  activeThemeKey: string | null;
  csrfToken: string | null;
  devTheme: string | null;
  reloadEpoch: number;
  onOptionsSaved?: () => void;
  onSelectInstalledTab: () => void;
  onApiError: (error: unknown, fallback: string) => void;
}

type LoadPresence = 'loading' | 'present' | 'empty';

export const ThemeOptionsAndFunctionsTab: React.FC<ThemeOptionsAndFunctionsTabProps> = ({
  owner, admin, guard, activeThemeKey,
  csrfToken,
  devTheme,
  reloadEpoch,
  onOptionsSaved,
  onSelectInstalledTab,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [optionsState, setOptionsState] = useState<LoadPresence>('loading');
  const [functionsState, setFunctionsState] = useState<LoadPresence>('loading');

  useEffect(() => {
    setOptionsState(activeThemeKey ? 'loading' : 'empty');
    setFunctionsState(activeThemeKey ? 'loading' : 'empty');
  }, [activeThemeKey, reloadEpoch]);

  const handleOptionsLoaded = useCallback((hasOptions: boolean) => {
    setOptionsState(hasOptions ? 'present' : 'empty');
  }, []);

  const handleFunctionsLoaded = useCallback((hasFunctions: boolean) => {
    setFunctionsState(hasFunctions ? 'present' : 'empty');
  }, []);

  if (!activeThemeKey) {
    return (
      <AdminEmptyState
        data-testid="theme-options-empty-state"
        action={
          <a
            href="#/appearance/themes"
            onClick={(e) => {
              e.preventDefault();
              onSelectInstalledTab();
            }}
            className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
          >
            {__('View installed themes')}
          </a>
        }
      >
        {__('Activate a theme to configure theme options and functions.')}
      </AdminEmptyState>
    );
  }

  const stillLoading = optionsState === 'loading' || functionsState === 'loading';
  const bothEmpty = optionsState === 'empty' && functionsState === 'empty';

  return (
    <div className="space-y-5">
      <StoreStyles theme={activeThemeKey} owner={owner} admin={admin} guard={guard}
        csrfToken={csrfToken} onApiError={onApiError} />
      <ThemeOptionsForm owner={owner} guard={guard}
        activeThemeKey={activeThemeKey}
        csrfToken={csrfToken}
        reloadEpoch={reloadEpoch}
        onSaved={onOptionsSaved}
        onApiError={onApiError}
        onLoadedState={handleOptionsLoaded}
      />
      <ThemeFunctionsSection
        csrfToken={csrfToken}
        devTheme={devTheme}
        reloadEpoch={reloadEpoch}
        onApiError={onApiError}
        onLoadedState={handleFunctionsLoaded}
      />
      {stillLoading && (
        <p role="status" className="text-sm text-zinc-600">
          {__('Loading theme settings…')}
        </p>
      )}
      {bothEmpty && (
        <AdminEmptyState
          data-testid="theme-options-empty-state"
          action={
            <a
              href="#/studio"
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('Open visual builder')}
            </a>
          }
        >
          {__('The active theme does not declare theme options or functions.')}
        </AdminEmptyState>
      )}
    </div>
  );
};
