import React from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { AdminLocaleState } from '../api/locales.ts';
import { GeneralSettingsPanel } from '../features/system/GeneralSettingsPanel.tsx';
import { MultilingualSettingsPage } from '../features/settings/MultilingualSettingsPage.tsx';
import { PermalinkSettingsPage } from '../features/settings/PermalinkSettingsPage.tsx';
import { ReadingSettingsPanel } from '../features/settings/ReadingSettingsPanel.tsx';
import { SeoPanel } from '../features/seo/SeoPanel.tsx';
import { SmtpSettingsPanel } from '../features/contact/SmtpSettingsPanel.tsx';
import { ApiMcpSettingsPage } from '../features/settings/ApiMcpSettingsPage.tsx';
import { CommerceSettingsPage } from '../features/commerce/CommerceSettingsPage.tsx';
import type { AuthUser } from '../types.ts';

interface AdminSettingsOutletProps {
  sub: string;
  requestEpoch: number;
  siteInstanceId: string;
  user: AuthUser | null;
  csrfToken: string | null;
  localeState: AdminLocaleState;
  onLocalesChanged: () => Promise<void>;
  onSettingsDirty: (dirty: boolean) => void;
  onPermalinkDirty: (dirty: boolean) => void;
  onReadingDirty: (dirty: boolean) => void;
  onCommerceStatusChanged: () => void;
  onApiError: (error: unknown, fallback: string) => void;
  scopedTaxonomyApiError: (error: unknown, fallback: string) => void;
}

export const AdminSettingsOutlet: React.FC<AdminSettingsOutletProps> = ({
  sub,
  requestEpoch,
  siteInstanceId,
  user,
  csrfToken,
  localeState,
  onLocalesChanged,
  onSettingsDirty,
  onPermalinkDirty,
  onReadingDirty,
  onCommerceStatusChanged,
  onApiError,
  scopedTaxonomyApiError,
}) => {
  const { __ } = useI18n();

  if (sub === 'general') {
    return (
      <GeneralSettingsPanel
        key={`general:${requestEpoch}`}
        csrfToken={csrfToken}
        localeState={localeState}
        onLocalesChanged={onLocalesChanged}
        onDirtyChange={onSettingsDirty}
        onApiError={(error) => scopedTaxonomyApiError(error, __("Site settings failed."))}
      />
    );
  }
  if (sub === 'multilingual') {
    return (
      <MultilingualSettingsPage
        key={`multilingual:${requestEpoch}`}
        onDirtyChange={onSettingsDirty}
        csrfToken={csrfToken}
        localeState={localeState}
        onLocalesChanged={onLocalesChanged}
        onApiError={(error) => scopedTaxonomyApiError(error, __("Site settings failed."))}
      />
    );
  }
  if (sub === 'permalinks') {
    return (
      <PermalinkSettingsPage
        key={`${siteInstanceId}:${user?.id ?? 'guest'}`}
        user={user}
        siteInstanceId={siteInstanceId}
        csrfToken={csrfToken}
        onApiError={(error) => scopedTaxonomyApiError(error, __("Permalink settings failed."))}
        onDirtyChange={onPermalinkDirty}
      />
    );
  }
  if (sub === 'reading') {
    return (
      <ReadingSettingsPanel
        key={`${siteInstanceId}:${user?.id ?? 'guest'}`}
        user={user}
        siteInstanceId={siteInstanceId}
        csrfToken={csrfToken}
        localeState={localeState}
        onApiError={(error) => scopedTaxonomyApiError(error, __("Reading settings failed."))}
        onDirtyChange={onReadingDirty}
      />
    );
  }
  if (sub === 'seo') {
    return (
      <SeoPanel
        csrfToken={csrfToken}
        localeState={localeState}
        onDirtyChange={onSettingsDirty}
        onApiError={(error) => onApiError(error, __("Homepage SEO failed."))}
      />
    );
  }
  if (sub === 'smtp') {
    return (
      <SmtpSettingsPanel
        onDirtyChange={onSettingsDirty}
        csrfToken={csrfToken}
        onApiError={(error) => onApiError(error, __("Email settings failed."))}
      />
    );
  }
  if (sub === 'api') {
    return (
      <ApiMcpSettingsPage
        csrfToken={csrfToken}
        onApiError={onApiError}
      />
    );
  }
  if (sub === 'commerce') {
    return (
      <CommerceSettingsPage
        csrfToken={csrfToken}
        onStatusChanged={onCommerceStatusChanged}
        onApiError={onApiError}
      />
    );
  }
  return null;
};
