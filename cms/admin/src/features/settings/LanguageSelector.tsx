import { useI18n } from '../../i18n/index.tsx';

// Standard BCP47 language tags. Existing regional or provider tags remain selectable.
const STANDARD_CODES = ['ar', 'bn', 'cs', 'da', 'de', 'el', 'en', 'en-GB', 'en-US', 'es', 'fa', 'fi', 'fr', 'he', 'hi', 'hu', 'id', 'it', 'ja', 'ko', 'ms', 'nl', 'no', 'pl', 'pt', 'pt-BR', 'ro', 'ru', 'sv', 'ta', 'th', 'tr', 'uk', 'ur', 'vi', 'zh', 'zh-CN', 'zh-TW'];
export function languageName(code: string, uiLocale: string): string {
  try { return new Intl.DisplayNames([uiLocale], { type: 'language' }).of(code) ?? code; }
  catch { return code; }
}
export function languageDirection(code: string): 'rtl' | 'ltr' {
  return /^(ar|fa|he|ur)(-|$)/i.test(code) ? 'rtl' : 'ltr';
}
export function LanguageSelector({ value, onChange, disabled, testId, excluded = [] }: {
  value: string; onChange: (code: string, label: string) => void; disabled: boolean; testId: string; excluded?: string[];
}) {
  const { __, uiLocale, bootstrap } = useI18n();
  const codes = Array.from(new Set([...STANDARD_CODES, ...bootstrap.available_locales.map(item => item.code), ...(value ? [value] : [])]));
  return <select className="h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900" required
    value={value} disabled={disabled} data-testid={testId} onChange={event => onChange(event.target.value, languageName(event.target.value, uiLocale))}>
    <option value="">{__("Choose a language")}</option>
    {codes.filter(code => !excluded.includes(code) || code === value).map(code => <option key={code} value={code}>{languageName(code, uiLocale)} ({code})</option>)}
  </select>;
}
