import type { RobotsPolicy } from '../../api/seoAuthoring.ts';
import {
  ADMIN_CHECKBOX_CLASS,
  ADMIN_CONTROL_CLASS,
  AdminButton,
  AdminSubPanel,
} from '../../components/AdminPrimitives.tsx';
import { __ } from '../../i18n/index.tsx';

export type RobotOptionKey = 'noindex' | 'nofollow' | 'nosnippet';

/** Translate raw robot directive keys into editor-friendly policy labels. */
export function robotOptionLabel(
  key: RobotOptionKey,
  translate: (msgid: string) => string = __,
): string {
  switch (key) {
    case 'noindex':
      return translate('Search indexing (noindex)');
    case 'nofollow':
      return translate('Follow links (nofollow)');
    case 'nosnippet':
      return translate('Text snippets (nosnippet)');
  }
}

export function RobotsFields({
  value,
  onChange,
  includeNoindex = false,
  disabled = false,
  embedded = false,
}: {
  value: RobotsPolicy;
  onChange: (value: RobotsPolicy) => void;
  includeNoindex?: boolean;
  disabled?: boolean;
  embedded?: boolean;
}) {
  const keys = (includeNoindex
    ? ['noindex', 'nofollow', 'nosnippet']
    : ['nofollow', 'nosnippet']) as readonly RobotOptionKey[];

  const content = (
    <>
      <legend className="sr-only">{__('Advanced robots')}</legend>
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-zinc-800">{__('Advanced robots')}</span>
        <AdminButton
          type="button"
          variant="ghost"
          size="sm"
          disabled={disabled}
          onClick={() => onChange({})}
        >
          {__('Use default')}
        </AdminButton>
      </div>
      {keys.map((key) => (
        <label key={key} className="flex items-center gap-2">
          <input
            type="checkbox"
            className={ADMIN_CHECKBOX_CLASS}
            checked={value[key] === true}
            disabled={disabled}
            onChange={(e) => {
              const next = { ...value };
              if (e.target.checked) next[key] = true;
              else delete next[key];
              onChange(next);
            }}
          />
          <span>{robotOptionLabel(key, __)}</span>
        </label>
      ))}
      <label className="flex flex-col gap-1 font-medium text-zinc-700">
        {__('Maximum image preview')}
        <select
          className={ADMIN_CONTROL_CLASS}
          value={value.max_image_preview ?? ''}
          disabled={disabled}
          onChange={(e) => {
            const next = { ...value };
            if (e.target.value) next.max_image_preview = e.target.value as RobotsPolicy['max_image_preview'];
            else delete next.max_image_preview;
            onChange(next);
          }}
        >
          <option value="">{__('Use default')}</option>
          <option value="none">{__('None')}</option>
          <option value="standard">{__('Standard')}</option>
          <option value="large">{__('Large')}</option>
        </select>
      </label>
      <p className="text-[11px] text-zinc-500">{__('Inherited restrictions still apply.')}</p>
    </>
  );

  if (embedded) {
    return (
      <fieldset disabled={disabled} className="m-0 min-w-0 space-y-2.5 border-0 p-0 text-xs text-zinc-700">
        {content}
      </fieldset>
    );
  }

  return (
    <AdminSubPanel as="fieldset" disabled={disabled} className="space-y-2.5 border border-zinc-200 text-xs text-zinc-700">
      {content}
    </AdminSubPanel>
  );
}
