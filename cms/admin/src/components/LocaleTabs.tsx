import React from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { AdminLocaleState } from '../api/locales.ts';
import { AdminTabs } from './AdminPrimitives.tsx';
interface LocaleTabsProps {
  localeState: AdminLocaleState;
  activeLocale: string;
  onSelectLocale: (code: string) => void;
  label?: string;
  testId?: string;
}
export const LocaleTabs: React.FC<LocaleTabsProps> = ({ localeState, activeLocale, onSelectLocale, label, testId = 'locale-tabs' }) => {
  const { __ } = useI18n();
  if (!localeState.hasMultipleLocales) return null;
  return <AdminTabs tabs={localeState.allLocales.map(item => ({
    id: item.code,
    label: `${item.label} (${item.code})${item.is_default ? ' ★' : ''}${!item.enabled ? ` · ${__("Disabled")}` : ''}`,
  }))} activeId={activeLocale} onChange={onSelectLocale} ariaLabel={label ?? __("Content language")} testId={testId} idPrefix={testId} />;
};
