import {
  ADMIN_CONTROL_CLASS,
  AdminAlert,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import type { CmsLocaleOption } from '../../types.ts';
import type { GeneralSettingsDraft, PublicSiteSettings } from '../../api/settings.ts';
import { useI18n } from '../../i18n/index.tsx';

export interface PublicIdentityDraft {
  public_origin: string | null;
  content_language: string;
}

const TEXTAREA_CLASS =
  'w-full max-w-3xl rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 ' +
  'focus:border-od-accent focus:outline-none disabled:opacity-50';

interface Props {
  draft: GeneralSettingsDraft;
  savedPublic: PublicSiteSettings;
  publicDraft: PublicIdentityDraft;
  availableLocales: readonly CmsLocaleOption[];
  contentLanguageLocked: boolean;
  isSecondaryLocale: boolean;
  saving: boolean;
  onGeneralChange: (patch: Partial<GeneralSettingsDraft>) => void;
  onPublicChange: (patch: Partial<PublicIdentityDraft>) => void;
}

export function GeneralIdentityLanguageFields({
  draft,
  savedPublic,
  publicDraft,
  availableLocales,
  contentLanguageLocked,
  isSecondaryLocale,
  saving,
  onGeneralChange,
  onPublicChange,
}: Props) {
  const { __ } = useI18n();

  return (
    <>
      <AdminSubPanel
        divider={false}
        as="section"
        aria-label={__('Site identity & domain')}
        className="space-y-4"
        data-testid="general-section-identity"
      >
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__('Site identity & domain')}</h3>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__('Configure website title, tagline and public URL origin.')}
          </p>
        </div>

        <div>
          <label htmlFor="od-site-title" className="mb-1 block text-sm font-medium text-zinc-800">
            {__('Website title')}
          </label>
          <input
            id="od-site-title"
            name="site_title"
            autoComplete="organization"
            required
            disabled={saving}
            className={ADMIN_CONTROL_CLASS}
            value={draft.site_title}
            onChange={(event) => onGeneralChange({ site_title: event.target.value })}
            aria-describedby="od-site-title-help"
          />
          <p id="od-site-title-help" className="mt-1 text-xs text-zinc-500">
            {__('1–120 Unicode characters, no control characters.')}
          </p>
        </div>

        <div>
          <label htmlFor="od-tagline" className="mb-1 block text-sm font-medium text-zinc-800">
            {__('Tagline')}
          </label>
          <textarea
            id="od-tagline"
            name="tagline"
            rows={3}
            disabled={saving}
            className={TEXTAREA_CLASS}
            value={draft.tagline}
            onChange={(event) => onGeneralChange({ tagline: event.target.value })}
            aria-describedby="od-tagline-help"
          />
          <p id="od-tagline-help" className="mt-1 text-xs text-zinc-500">
            {__('Short description, up to 240 Unicode characters.')}
          </p>
        </div>

        {!savedPublic.public_origin && !isSecondaryLocale && (
          <AdminAlert tone="warning" data-testid="missing-origin-prompt">
            {__('Public origin is not configured. Public pages still work but omit absolute canonical/OG URLs and sitemap.xml until a domain is configured.')}
          </AdminAlert>
        )}

        <div>
          <label htmlFor="od-public-origin" className="mb-1 block text-sm font-medium text-zinc-800">
            {__('Public origin')}
          </label>
          <input
            id="od-public-origin"
            name="public_origin"
            type="text"
            placeholder="https://example.com"
            disabled={isSecondaryLocale || saving}
            className={ADMIN_CONTROL_CLASS}
            value={publicDraft.public_origin ?? ''}
            onChange={(event) =>
              onPublicChange({ public_origin: event.target.value === '' ? null : event.target.value })
            }
            aria-describedby="od-public-origin-help"
          />
          <p id="od-public-origin-help" className="mt-1 text-xs text-zinc-500">
            {isSecondaryLocale
              ? __('Public origin applies to the whole website and can only be edited in the default content language.')
              : __('Enter only scheme + host (+ optional port), e.g. https://example.com. Leave blank to clear.')}
          </p>
        </div>
      </AdminSubPanel>

      <AdminSubPanel
        as="section"
        aria-label={__('Language')}
        className="space-y-4"
        data-testid="general-section-language"
      >
        <div>
          <h3 className="text-base font-semibold text-zinc-950">{__('Language')}</h3>
          <p className="mt-0.5 text-xs text-zinc-500">
            {__('Choose the admin interface language and HTML lang tag for public pages.')}
          </p>
        </div>

        <div>
          <label htmlFor="od-cms-locale" className="mb-1 block text-sm font-medium text-zinc-800">
            {__('CMS Language')}
          </label>
          <select
            id="od-cms-locale"
            data-testid="cms-locale-select"
            className={ADMIN_CONTROL_CLASS}
            value={draft.cms_locale}
            disabled={isSecondaryLocale || saving}
            onChange={(event) => onGeneralChange({ cms_locale: event.target.value })}
            aria-describedby="od-cms-locale-help"
          >
            {draft.cms_locale && !availableLocales.some((option) => option.code === draft.cms_locale) && (
              <option value={draft.cms_locale}>{draft.cms_locale}</option>
            )}
            {availableLocales.map((option) => (
              <option key={option.code} value={option.code}>
                {option.native_name} — {option.english_name} ({option.code})
              </option>
            ))}
          </select>
          <p id="od-cms-locale-help" className="mt-1 text-xs text-zinc-500">
            {isSecondaryLocale
              ? __('CMS Language applies to the whole website and can only be edited in the default content language.')
              : __('Changes the admin interface language, independently of the website content language.')}
          </p>
          {availableLocales.some((option) => option.code === draft.cms_locale && !option.installed) && (
            <AdminAlert tone="warning" className="mt-2 max-w-3xl" data-testid="cms-locale-fallback">
              {__('This translation is not installed. The CMS will use English until the translation is available.')}
            </AdminAlert>
          )}
        </div>

        <div>
          <label htmlFor="od-content-language" className="mb-1 block text-sm font-medium text-zinc-800">
            {__('Content Language (HTML lang)')}
          </label>
          <input
            id="od-content-language"
            name="content_language"
            type="text"
            required
            maxLength={35}
            className={ADMIN_CONTROL_CLASS}
            disabled={contentLanguageLocked || isSecondaryLocale || saving}
            value={publicDraft.content_language}
            onChange={(event) => onPublicChange({ content_language: event.target.value })}
            aria-describedby="od-content-language-help"
          />
          <p id="od-content-language-help" className="mt-1 text-xs text-zinc-500">
            {contentLanguageLocked
              ? __('Multilingual support is enabled or secondary languages are stored. Manage the default language in Settings → Multilingual.')
              : isSecondaryLocale
                ? __('The default content language can only be edited in the default language tab.')
                : __('ASCII BCP47 code (e.g. vi, en, en-US), up to 35 bytes. Does not change the Admin language.')}
          </p>
          <p className="mt-1.5 text-xs">
            <a
              href="#/settings/multilingual"
              className="text-od-accent underline transition-colors hover:text-od-accent-hover focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
            >
              {__('Manage content languages in Settings → Multilingual.')}
            </a>
          </p>
        </div>
      </AdminSubPanel>
    </>
  );
}
