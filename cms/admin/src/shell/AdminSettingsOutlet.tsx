import React from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { AdminLocaleState } from '../api/locales.ts';
import { AdminButton, AdminEmptyState, AdminPageHeader } from '../components/AdminPrimitives.tsx';
import { PerformancePage } from '../features/system/PerformancePage.tsx';
import { GeneralSettingsPanel } from '../features/system/GeneralSettingsPanel.tsx';
import { MultilingualSettingsPage } from '../features/settings/MultilingualSettingsPage.tsx';
import { PermalinkSettingsPage } from '../features/settings/PermalinkSettingsPage.tsx';
import { ReadingSettingsPanel } from '../features/settings/ReadingSettingsPanel.tsx';
import { SeoPanel } from '../features/seo/SeoPanel.tsx';
import { SmtpSettingsPanel } from '../features/contact/SmtpSettingsPanel.tsx';
import { ApiMcpSettingsPage } from '../features/settings/ApiMcpSettingsPage.tsx';
import { CommerceModuleSettingsPage } from '../features/commerce/CommerceModuleSettingsPage.tsx';
import type { AuthUser } from '../types.ts';

interface AdminSettingsOutletProps {
  sub: string;
  initialTab?: string;
  commerceEnabled: boolean;
  requestEpoch: number;
  siteInstanceId: string;
  user: AuthUser | null;
  csrfToken: string | null;
  localeState: AdminLocaleState;
  onLocalesChanged: () => Promise<void>;
  onSettingsDirty: (dirty: boolean) => void;
  onPermalinkDirty: (dirty: boolean) => void;
  onReadingDirty: (dirty: boolean) => void;
  onCommerceDirty: (dirty: boolean) => void;
  onCommerceStatusChanged: () => void;
  onNavigateHash: (hash: string) => void;
  onApiError: (error: unknown, fallback: string) => void;
  scopedTaxonomyApiError: (error: unknown, fallback: string) => void;
}

export const AdminSettingsOutlet: React.FC<AdminSettingsOutletProps> = ({
  sub,
  initialTab,
  commerceEnabled,
  requestEpoch,
  siteInstanceId,
  user,
  csrfToken,
  localeState,
  onLocalesChanged,
  onSettingsDirty,
  onPermalinkDirty,
  onReadingDirty,
  onCommerceDirty: _onCommerceDirty,
  onCommerceStatusChanged,
  onNavigateHash,
  onApiError,
  scopedTaxonomyApiError,
}) => {
  const { __ } = useI18n();

  if (sub === 'performance' && user) {
    const scope = siteInstanceId + ':' + user.id;
    return <PerformancePage initialTab={initialTab} navigate={onNavigateHash} key={scope} scope={scope} csrf={csrfToken} dirty={onSettingsDirty} onError={scopedTaxonomyApiError} />;
  }
  if (sub === 'general') {
    return (
      <GeneralSettingsPanel
        key={`general:${requestEpoch}`}
        initialTab={initialTab}
        csrfToken={csrfToken}
        localeState={localeState}
        onLocalesChanged={onLocalesChanged}
        onDirtyChange={onSettingsDirty}
        onNavigateHash={onNavigateHash}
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
        commerceEnabled={commerceEnabled}
        initialTab={initialTab}
        onNavigateHash={onNavigateHash}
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
      <CommerceModuleSettingsPage
        csrfToken={csrfToken}
        onNavigateHash={onNavigateHash}
        onStatusChanged={onCommerceStatusChanged}
        onApiError={onApiError}
      />
    );
  }
  return (
    <section className="min-w-0 space-y-5" data-testid="settings-not-found" aria-labelledby="settings-not-found-heading">
      <AdminPageHeader
        eyebrow={__('Settings')}
        title={<span id="settings-not-found-heading">{__('Settings page not found')}</span>}
      />
      <AdminEmptyState
        action={
          <AdminButton variant="primary" onClick={() => onNavigateHash('#/settings/general')}>
            {__('Back to General settings')}
          </AdminButton>
        }
      >
        {__('This settings section does not exist or has moved.')}
      </AdminEmptyState>
    </section>
  );
};
