import React from 'react';
import { AdminAlert } from '../../components/AdminPrimitives.tsx';

interface ThemeEditorAlertsProps {
  readonlyReason: string | null;
  devTheme: string | null;
  selectedThemeId: string;
  errorMsg: string;
  notice: string;
  warnings: string[];
  __: (key: string, params?: Record<string, string>) => string;
}

export const ThemeEditorAlerts: React.FC<ThemeEditorAlertsProps> = ({
  readonlyReason,
  devTheme,
  selectedThemeId,
  errorMsg,
  notice,
  warnings,
  __,
}) => (
  <>
    {readonlyReason === 'safe_mode' && (
      <AdminAlert tone="warning" data-testid="theme-editor-readonly-banner">
        {__('Safe Mode is active. Theme files are read-only until recovery is completed.')}
      </AdminAlert>
    )}
    {readonlyReason === 'immutable_revision' && (
      <AdminAlert tone="warning" data-testid="theme-editor-readonly-banner">
        {__('Immutable ZIP revisions cannot be edited directly. Install a folder theme to edit live.')}
      </AdminAlert>
    )}
    {devTheme && devTheme === selectedThemeId && (
      <AdminAlert tone="info">
        {__('--dev-theme overlay is mounted for {{theme}}; public pages may serve the dev overlay folder.', { theme: devTheme })}
      </AdminAlert>
    )}
    {errorMsg && <AdminAlert tone="error" data-testid="theme-editor-error">{errorMsg}</AdminAlert>}
    {notice && <AdminAlert tone="success" data-testid="theme-editor-notice">{notice}</AdminAlert>}
    {warnings.map((w, idx) => <AdminAlert key={idx} tone="warning">{w}</AdminAlert>)}
  </>
);
