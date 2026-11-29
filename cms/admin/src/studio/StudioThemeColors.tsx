import { createContext, useMemo, type ReactNode } from 'react';
import type { ThemeOptionsSnapshot } from '../api/themes.ts';
import type { FieldSpec } from '../fields/types.ts';

export const StudioThemeColors = createContext<Array<{ value: string; title: string }>>([]);
export function StudioThemeColorsProvider({ snapshot, values, children }: {
  snapshot: ThemeOptionsSnapshot | null; values: Record<string, unknown> | null; children: ReactNode;
}) {
  const colors = useMemo(() => {
    const out = new Map<string, string>();
    const visit = (fields: FieldSpec[], current: Record<string, unknown>) => fields.forEach(field => {
      const value = current[field.key] ?? field.default;
      if (field.type === 'color' && typeof value === 'string' && /^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(value)) out.set(value, field.label || field.key);
      if (field.fields && value && typeof value === 'object' && !Array.isArray(value)) visit(field.fields, value as Record<string, unknown>);
    });
    if (snapshot) visit(snapshot.fields, values ?? snapshot.values);
    return Array.from(out, ([value, title]) => ({ value, title }));
  }, [snapshot, values]);
  return <StudioThemeColors.Provider value={colors}>{children}</StudioThemeColors.Provider>;
}
