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
  const id=`${testId}-choices`;
  return <span className="flex flex-col gap-1">
    <input className="h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 focus:border-od-accent focus:outline-none disabled:opacity-50" required maxLength={35}
      list={id} value={value} disabled={disabled} data-testid={testId} placeholder={__("Choose a language")}
      onChange={event=>onChange(event.target.value,languageName(event.target.value,uiLocale))}/>
    <datalist id={id}>{codes.filter(code=>!excluded.includes(code)||code===value).map(code=><option key={code} value={code}>{languageName(code,uiLocale)}</option>)}</datalist>
    <span className="text-xs font-normal text-zinc-500">{__('Choose a suggestion or enter another BCP47 tag.')}</span>
  </span>;
}
