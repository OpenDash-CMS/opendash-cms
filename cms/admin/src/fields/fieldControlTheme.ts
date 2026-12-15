import { createContext, useContext } from 'react';
import { ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS } from '../components/AdminPrimitives.tsx';
import type { FieldSurfaceVariant, FieldType } from './types.ts';

export type { FieldSurfaceVariant };

export const FieldThemeColors = createContext<Array<{ value: string; title: string }>>([]);
export const FieldVariantContext = createContext<FieldSurfaceVariant>('admin');

export function useFieldVariant(): FieldSurfaceVariant {
  return useContext(FieldVariantContext);
}

/** Field types whose container spans full width even when label_placement === 'left'. */
export const LEFT_LABEL_EXEMPT_TYPES: ReadonlySet<FieldType> = new Set<FieldType>([
  'group',
  'repeater',
  'richtext',
  'boolean',
  'message',
]);

export const FIELD_CONTROL_GRID_CLASS =
  'od-field-control grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2 gap-y-1.5';

const STUDIO_COMPACT_INPUT_CLASS =
  'h-8 min-w-0 w-full rounded-md border border-zinc-300 bg-white px-2.5 text-xs text-zinc-900 ' +
  'placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 ' +
  'focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:opacity-60';

export function fieldInputClass(variant: FieldSurfaceVariant): string {
  return variant === 'admin' ? ADMIN_CONTROL_CLASS : STUDIO_COMPACT_INPUT_CLASS;
}

export function fieldTextareaClass(variant: FieldSurfaceVariant, isCode = false): string {
  const base =
    variant === 'admin'
      ? 'min-w-0 w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 ' +
        'placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 ' +
        'focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:text-zinc-500'
      : 'min-w-0 w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-xs text-zinc-900 ' +
        'placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 ' +
        'focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:text-zinc-500';
  return isCode ? `${base} font-mono` : base;
}

export function fieldCheckboxClass(variant: FieldSurfaceVariant): string {
  return variant === 'admin'
    ? ADMIN_CHECKBOX_CLASS
    : 'h-3.5 w-3.5 shrink-0 rounded border-zinc-300 accent-od-accent focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
}

export function fieldRadioClass(variant: FieldSurfaceVariant): string {
  return variant === 'admin'
    ? 'h-4 w-4 shrink-0 border-zinc-300 accent-od-accent focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50'
    : 'h-3.5 w-3.5 shrink-0 border-zinc-300 accent-od-accent focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';
}

export function fieldChoiceChipClass(variant: FieldSurfaceVariant, active: boolean): string {
  const size = variant === 'admin' ? 'px-2.5 py-1 text-xs' : 'px-2 py-0.5 text-[11px]';
  const tone = active
    ? 'border-od-accent bg-od-accent-soft text-od-accent font-medium'
    : 'border-zinc-200 bg-white text-zinc-700 hover:border-zinc-300';
  return `inline-flex items-center gap-1.5 rounded-md border transition-colors ${size} ${tone}`;
}

export function fieldLabelTextClass(variant: FieldSurfaceVariant): string {
  return variant === 'admin'
    ? 'text-sm font-medium text-zinc-800'
    : 'text-xs font-semibold text-zinc-800';
}

export function fieldMicroButtonClass(variant: FieldSurfaceVariant): string {
  return variant === 'admin'
    ? 'inline-flex h-8 w-8 items-center justify-center rounded border border-zinc-200 bg-white text-xs text-zinc-600 transition-colors hover:bg-zinc-100 hover:text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40'
    : 'inline-flex h-7 w-7 items-center justify-center rounded border border-zinc-200 bg-white text-xs text-zinc-600 transition-colors hover:bg-zinc-100 hover:text-zinc-900 focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-40';
}
