import type { ImportPlan, SampleGroup } from '../../api/themes.ts';
import { useI18n } from '../../i18n/index.tsx';

export function sampleGroupLabel(
  group: SampleGroup | string,
  __: (text: string) => string,
): string {
  switch (group) {
    case 'pages':
      return __('Pages');
    case 'menus':
      return __('Menus');
    case 'media':
      return __('Media');
    case 'settings':
      return __('Settings');
    default:
      return group;
  }
}

export function ThemeImportDryRunPreview({ plan }: { plan: ImportPlan }) {
  const { __ } = useI18n();
  return (
    <div className="overflow-x-auto rounded-lg border border-zinc-200" data-testid="theme-import-plan-items">
      <table className="w-full min-w-[480px] border-collapse text-left text-xs">
        <thead className="border-b border-zinc-200 bg-zinc-50 text-[11px] font-semibold uppercase tracking-wider text-zinc-600">
          <tr>
            <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Type')}</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Item')}</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Action')}</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2">{__('Details')}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-zinc-200/70">
          {plan.items.map((item, index) => (
            <tr key={`${item.resource_kind}:${item.object_key}:${index}`}>
              <td className="px-3 py-2">{sampleGroupLabel(item.resource_kind, __)}</td>
              <td className="px-3 py-2">{item.logical_target || item.object_key}</td>
              <td className="px-3 py-2">
                {item.action === 'create' ? __('Create') : item.action === 'skip' ? __('Skip') : __('Missing dependency')}
              </td>
              <td className="px-3 py-2">
                {item.reason || item.publication_implication}
                {item.dependencies.length > 0 && (
                  <span> · {__('Depends on: {{items}}', { items: item.dependencies.join(', ') })}</span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
