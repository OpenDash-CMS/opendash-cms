import { useAdminConfirm } from '../../components/AdminConfirmProvider.tsx';
import { useI18n } from '../../i18n/index.tsx';
import type { responsiveState } from '../helpers.ts';
import type { FieldViewport } from '../types.ts';

export function ResponsiveActions({ state, viewport, disabled, onReset }: {
  state: ReturnType<typeof responsiveState>;
  viewport: FieldViewport;
  disabled: boolean;
  onReset(): void;
}) {
  const { __ } = useI18n();
  const confirm = useAdminConfirm();
  const source = state.source === 'desktop' ? __('From Desktop') :
    state.source === 'tablet' ? __('From Tablet') :
    state.source === 'shared' ? __('All devices') :
    state.source === 'default' ? __('Default') :
    state.source === 'own' ? __('Set on this device') : __('Not set');
  return <div className="flex flex-wrap items-center justify-between gap-1 text-xs text-zinc-600" data-source={state.source}>
    <span>{source}</span>
    {state.canReset && !disabled && <button type="button"
      className="min-h-7 rounded px-1.5 font-medium text-od-accent hover:bg-od-accent-soft"
      onClick={async () => {
        if (viewport !== 'desktop' || await confirm(__('Remove Tablet and Mobile overrides? Desktop will be kept.'))) onReset();
      }}>{viewport === 'desktop' ? __('Reset Tablet and Mobile') : __('Reset')}</button>}
  </div>;
}
