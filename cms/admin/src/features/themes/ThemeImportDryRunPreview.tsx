import type { ImportPlan } from '../../api/themes.ts';
import { __ } from '../../i18n/index.tsx';
export function ThemeImportDryRunPreview({ plan }: { plan: ImportPlan }) {
  return <div className="overflow-x-auto" data-testid="theme-import-plan-items">
    <table className="w-full text-left text-xs"><thead><tr>
      <th className="p-2">{__('Type')}</th><th className="p-2">{__('Item')}</th><th className="p-2">{__('Action')}</th><th className="p-2">{__('Details')}</th>
    </tr></thead><tbody>{plan.items.map((item, index) => <tr key={`${item.resource_kind}:${item.object_key}:${index}`} className="border-t">
      <td className="p-2">{item.resource_kind}</td><td className="p-2">{item.logical_target || item.object_key}</td>
      <td className="p-2">{item.action === 'create' ? __('Create') : item.action === 'skip' ? __('Skip') : __('Missing dependency')}</td>
      <td className="p-2">{item.reason || item.publication_implication}{item.dependencies.length > 0 && <span> · {__('Depends on: {{items}}', { items: item.dependencies.join(', ') })}</span>}</td>
    </tr>)}</tbody></table>
  </div>;
}
