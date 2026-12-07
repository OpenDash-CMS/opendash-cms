import type { FieldSpec } from './fields/types.ts';

export type Role = 'admin' | 'editor';
export type PublicCspMode = 'off' | 'permissive' | 'strict';
export type UnfilteredHtmlPolicy = 'admin_and_editor' | 'admin_only' | 'none';
export type TwoFactorPolicy = 'optional' | 'require_admin' | 'require_all';

export interface AuthUser {
  id: number;
  username: string;
  role: Role;
  email?: string | null;
  totp_enabled?: boolean;
  hub_mode_enabled?: boolean;
}

export interface AuthResponse {
  user: AuthUser;
  csrf_token: string;
  site_instance_id?: string;
  unfiltered_html_enabled?: boolean;
  unfiltered_html_policy?: UnfilteredHtmlPolicy;
  totp_setup_required?: boolean;
  mfa_required?: boolean;
  hub_mode_enabled?: boolean;
}

export interface LoginMfaChallengeResponse {
  mfa_required: true;
  challenge_token: string;
  expires_in_secs: number;
}

export type LoginOutcome = AuthResponse | LoginMfaChallengeResponse;

/** Declarative block.json v1 DTOs, mirrored from opendash-core/block_schema.rs.
 * Unknown persisted values are retained by Builder and sent back unchanged. */
export type BlockPropValue =
  | string | number | boolean | null
  | BlockPropValue[] | { [key: string]: BlockPropValue };
export type BlockCategory =
  | 'layout'
  | 'media'
  | 'interactive'
  | 'content'
  | 'marketing'
  | 'template'
  | 'plugin';
export interface DefaultChildSpec {
  block_id: string;
  props?: Record<string, unknown>;
  children?: DefaultChildSpec[];
}
export interface BlockPresetSpec {
  key: string;
  title: string;
  icon?: string | null;
  props?: Record<string, unknown>;
  children?: DefaultChildSpec[];
}
export interface BlockSchema {
  schema_version: 1;
  id: string;
  title: string;
  category: BlockCategory;
  icon?: string | null;
  render: string;
  supports_children?: boolean;
  allowed_parents?: string[] | null;
  allowed_children?: string[] | null;
  allowed_contexts?: string[] | null;
  default_children?: DefaultChildSpec[];
  presets?: BlockPresetSpec[];
  fields: FieldSpec[];
}
export interface BlockCatalogItemDto {
  block_id: string;
  owner_kind: 'core' | 'theme' | 'plugin';
  owner_id: string;
  status: 'active' | 'provider_inactive';
  declaration_state: 'declared' | 'withdrawn';
  schema: BlockSchema;
}

export interface BlockData {
  type: string;
  values: Record<string, string>;
}

export type HookSubscriptionDecl = string | { event: string; priority?: number };

export interface PluginPermissions {
  sqlite: string[];
  http: string[];
  content_read?: string[];
  content_write?: string[];
  content_delete?: string[];
  content_trash_read?: string[];
  content_restore?: string[];
  content_purge?: string[];
  hooks?: HookSubscriptionDecl[];
  filters?: HookSubscriptionDecl[];
  routes?: string[];
  actions?: string[];
  admin_extensions?: boolean;
  cron?: boolean;
  email?: boolean;
  env?: string[];
}

export interface PluginLifecycleConfirmation {
  confirmation_id: string;
  operation: 'purge' | 'restore';
  type_key: string;
  entry_id: number;
  locale: string;
  title: string;
  slug: string;
  version: number;
  expires_at: string;
}

export interface PluginSummary {
  install_generation?: number;
  availability?: 'ready' | 'missing' | 'invalid';
  error_code?: string | null;

  id: string;
  version: string;
  name: string;
  description: string;
  enabled: boolean;
  cas_version?: number;
  permissions: PluginPermissions;
  public_assets?: string[];
  last_error: string | null;
  installed_at: string;
  updated_at: string;
  source_kind?: string;
  source_origin?: string;
  editable?: boolean;
  folder_slug?: string;
}

export interface PluginRunResult {
  success: boolean;
  data: unknown;
  error?: string | null;
  code?: string | null;
  correlation_id: string;
  confirmation?: PluginLifecycleConfirmation;
}

export type PluginSecretValue =
  | { configured: boolean }
  | string
  | { clear: true }
  | null;

export interface PluginSettingsSnapshot {
  plugin_id: string;
  version: number;
  fields: FieldSpec[];
  values: Record<string, unknown>;
  updated_at: string;
}

export interface CmsLocaleOption {
  code: string;
  bcp47: string;
  native_name: string;
  english_name: string;
  direction: 'ltr' | 'rtl';
  installed: boolean;
  translation_coverage: number;
}

export interface AdminI18nBootstrap {
  configured_locale: string;
  effective_locale: string;
  effective_bcp47: string;
  effective_direction: 'ltr' | 'rtl';
  configured_installed: boolean;
  catalog_version: string;
  available_locales: CmsLocaleOption[];
  catalog_etag?: string;
  catalog_url?: string;
  timezone: string;
  date_format: string;
  time_format: string;
  public_csp_mode?: PublicCspMode;
  unfiltered_html_policy?: UnfilteredHtmlPolicy;
  recovery_safe_mode?: boolean;
}
