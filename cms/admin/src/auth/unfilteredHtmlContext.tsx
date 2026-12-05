import { createContext, useContext, type ReactNode } from 'react';
import { useI18n } from '../i18n/index.tsx';
import type { Role, UnfilteredHtmlPolicy } from '../types.ts';

const UnfilteredHtmlContext = createContext<boolean>(false);

export function computeUnfilteredHtmlAllowed(
  policy: UnfilteredHtmlPolicy | undefined,
  userRole: Role | null | undefined,
  recoverySafeMode?: boolean,
): boolean {
  if (recoverySafeMode) return false;
  if (policy === 'admin_and_editor') return Boolean(userRole);
  if (policy === 'admin_only') return userRole === 'admin';
  return false;
}

export function UnfilteredHtmlProvider({
  userRole,
  authPolicy,
  children,
}: {
  userRole: Role | null | undefined;
  authPolicy: UnfilteredHtmlPolicy | null;
  children: ReactNode;
}) {
  const { bootstrap } = useI18n();
  const policy = bootstrap.unfiltered_html_policy ?? authPolicy ?? undefined;
  const enabled = computeUnfilteredHtmlAllowed(policy, userRole, bootstrap.recovery_safe_mode);
  return <UnfilteredHtmlContext.Provider value={enabled}>{children}</UnfilteredHtmlContext.Provider>;
}

export function useUnfilteredHtmlEnabled(): boolean {
  return useContext(UnfilteredHtmlContext);
}
