import { __ } from '../i18n/index.tsx';
import { requestJson } from './client.ts';

export type DesignTokenGroup = 'colors' | 'fonts' | 'radii' | 'spacing' | 'shadows';

export interface ThemeDesignTokens {
  colors?: Record<string, string>;
  fonts?: Record<string, string>;
  radii?: Record<string, string>;
  spacing?: Record<string, string>;
  shadows?: Record<string, string>;
}

export interface AdminDesignTokensSnapshot {
  version: number;
  theme_id: string | null;
  override_tokens: ThemeDesignTokens;
  base_tokens: ThemeDesignTokens;
  effective_tokens: ThemeDesignTokens;
  theme_file_writable: boolean;
}

export function getAdminDesignTokens(signal?: AbortSignal): Promise<AdminDesignTokensSnapshot> {
  return requestJson<AdminDesignTokensSnapshot>('/api/admin/settings/design-tokens', {
    signal,
    defaultErrorMessage: __('Could not load design tokens.'),
  });
}

export function saveAdminDesignTokens(
  tokens: ThemeDesignTokens,
  version: number,
  csrfToken: string,
): Promise<AdminDesignTokensSnapshot> {
  return requestJson<AdminDesignTokensSnapshot>('/api/admin/settings/design-tokens', {
    method: 'PUT',
    contentType: 'application/json',
    body: JSON.stringify({ tokens }),
    csrfToken,
    ifMatch: `"v${version}"`,
    defaultErrorMessage: __('Could not save design tokens.'),
  });
}
