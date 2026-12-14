import React, { useCallback, useEffect, useState } from 'react';
import { AdminEmptyState } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';
import { ThemeFunctionsSection } from './ThemeFunctionsSection.tsx';

export interface ThemeOptionsAndFunctionsTabProps {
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
  activeThemeKey,
  csrfToken,
  devTheme,
  reloadEpoch,
  onSelectInstalledTab,
  onApiError,
}) => {
  const { __ } = useI18n();
  const [functionsState, setFunctionsState] = useState<LoadPresence>('loading');

  useEffect(() => {
    setFunctionsState(activeThemeKey ? 'loading' : 'empty');
  }, [activeThemeKey, reloadEpoch]);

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

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 pb-4">
        <p className="text-sm text-zinc-600">
          {__('Colors, typography, contact info, and visual theme options are managed in Customize Studio with live preview.')}
        </p>
        <a
          href="#/studio"
          data-testid="themes-options-open-studio"
          className="inline-flex h-8 shrink-0 items-center rounded-md border border-zinc-300 bg-white px-3 text-xs font-medium text-zinc-800 no-underline transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
        >
          {__('Open Customize Studio')}
        </a>
      </div>
      <ThemeFunctionsSection
        csrfToken={csrfToken}
        devTheme={devTheme}
        reloadEpoch={reloadEpoch}
        onApiError={onApiError}
        onLoadedState={handleFunctionsLoaded}
      />
      {functionsState === 'loading' && (
        <p role="status" className="text-sm text-zinc-600">
          {__('Loading theme settings…')}
        </p>
      )}
    </div>
  );
};
