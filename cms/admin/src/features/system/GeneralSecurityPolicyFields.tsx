import { AdminAlert } from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';
import type { GeneralSettingsDraft } from '../../api/settings.ts';
import type { PublicCspMode, UnfilteredHtmlPolicy } from '../../types.ts';

const FIELD_CLASS =
  'h-9 w-full max-w-xl rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 ' +
  'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-od-accent';

interface Props {
  draft: GeneralSettingsDraft;
  isSecondaryLocale: boolean;
  saving: boolean;
  recoverySafeMode: boolean;
  onChange: (patch: Partial<GeneralSettingsDraft>) => void;
}

export function GeneralSecurityPolicyFields({
  draft,
  isSecondaryLocale,
  saving,
  recoverySafeMode,
  onChange,
}: Props) {
  const locked = isSecondaryLocale || saving || recoverySafeMode;
  const cspOptions: ReadonlyArray<{ value: PublicCspMode; text: string }> = [
    { value: 'off', text: __('Off (Open default — allows external scripts, inline HTML and embeds)') },
    { value: 'permissive', text: __('Permissive (Allows HTTPS/self scripts & styles + iframe guard)') },
    { value: 'strict', text: __('Strict (Script nonce + tight CSP)') },
  ];
  const htmlOptions: ReadonlyArray<{ value: UnfilteredHtmlPolicy; text: string }> = [
    { value: 'admin_and_editor', text: __('Admin & Editor (Open HTML/CSS/JS authoring)') },
    { value: 'admin_only', text: __('Admin only (Sanitizes new Editor HTML)') },
    { value: 'none', text: __('Disabled (Sanitize all rich-text & HTML blocks)') },
  ];
  return (
    <div className="space-y-4 border-t border-zinc-200 pt-4">
      {recoverySafeMode && (
        <AdminAlert tone="warning" className="max-w-xl" data-testid="recovery-safe-mode-policy-warning">
          {__('Recovery safe mode is active. Public CSP is forced to Strict and unfiltered HTML is disabled.')}
        </AdminAlert>
      )}
      <div>
        <label htmlFor="od-public-csp-mode" className="mb-1 block text-sm font-medium text-zinc-800">
          {__('Public Content Security Policy')}
        </label>
        <select
          id="od-public-csp-mode"
          data-testid="public-csp-mode-select"
          className={FIELD_CLASS}
          value={draft.public_csp_mode ?? 'off'}
          disabled={locked}
          onChange={(event) => onChange({ public_csp_mode: event.target.value as PublicCspMode })}
          aria-describedby="od-public-csp-mode-help"
        >
          {cspOptions.map((opt) => (
            <option key={opt.value} value={opt.value}>{opt.text}</option>
          ))}
        </select>
        <p id="od-public-csp-mode-help" className="mt-1 text-xs text-zinc-500">
          {isSecondaryLocale
            ? __('Security policies apply globally and can only be changed in the default content language.')
            : __('Controls the Content-Security-Policy header on public pages. Admin routes always keep a strict policy.')}
        </p>
      </div>
      <div>
        <label htmlFor="od-unfiltered-html-policy" className="mb-1 block text-sm font-medium text-zinc-800">
          {__('Unfiltered HTML policy')}
        </label>
        <select
          id="od-unfiltered-html-policy"
          data-testid="unfiltered-html-policy-select"
          className={FIELD_CLASS}
          value={draft.unfiltered_html_policy ?? 'admin_and_editor'}
          disabled={locked}
          onChange={(event) => onChange({ unfiltered_html_policy: event.target.value as UnfilteredHtmlPolicy })}
          aria-describedby="od-unfiltered-html-policy-help"
        >
          {htmlOptions.map((opt) => (
            <option key={opt.value} value={opt.value}>{opt.text}</option>
          ))}
        </select>
        <p id="od-unfiltered-html-policy-help" className="mt-1 text-xs text-zinc-500">
          {isSecondaryLocale
            ? __('Security policies apply globally and can only be changed in the default content language.')
            : __('Controls which roles can save and render raw HTML, styles, scripts, and embeds in RichText and HTML blocks.')}
        </p>
      </div>
    </div>
  );
}
