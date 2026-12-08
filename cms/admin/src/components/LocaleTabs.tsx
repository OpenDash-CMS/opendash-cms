import React from 'react';
import type { AdminLocaleState } from '../api/locales.ts';
import { useI18n } from '../i18n/index.tsx';
import { AdminTabs } from './AdminPrimitives.tsx';

interface LocaleTabsProps {
  localeState: AdminLocaleState;
  activeLocale: string;
  onSelectLocale: (code: string) => void;
  label?: string;
  testId?: string;
  wrap?: boolean;
  dirtyByLocale?: Record<string, boolean>;
}

export const LocaleTabs: React.FC<LocaleTabsProps> = ({
  localeState,
  activeLocale,
  onSelectLocale,
  label,
  testId = 'locale-tabs',
  wrap = true,
  dirtyByLocale,
}) => {
  const { __ } = useI18n();
  if (!localeState.hasMultipleLocales) return null;
  return (
    <AdminTabs
      tabs={localeState.allLocales.map((item) => ({
        id: item.code,
        label: `${item.label} (${item.code})${item.is_default ? ' ★' : ''}${!item.enabled ? ` · ${__('Disabled')}` : ''}`,
        dirty: Boolean(dirtyByLocale?.[item.code]),
      }))}
      activeId={activeLocale}
      onChange={onSelectLocale}
      ariaLabel={label ?? __('Content language')}
      testId={testId}
      idPrefix={testId}
      wrap={wrap}
    />
  );
};
