/**
 * OpenDash CMS Unified JS Runtime Type Definitions (`functions.js` & `plugin.js`).
 *
 * Executed inside the isolated `--plugin-worker` powered by `boa_engine`.
 * Top-level evaluation is strictly for handler registration (`od.on`, `od.addFilter`,
 * `od.addAction`, `od.addRoute`). All Host Ops (`od.kv.*`, `od.content.*`, etc.)
 * MUST be invoked inside registered handler callbacks.
 */

export type ExecutionPrincipal = "admin" | "editor" | "public" | "system";
export type EnvelopeKind = "hook" | "filter" | "action" | "route" | "cron" | "job";

export interface OdEnvelope<TPayload = Record<string, unknown>> {
  envelope_version: 2;
  kind: EnvelopeKind;
  event: string;
  occurred_at_ms: number;
  correlation_id: string;
  locale?: string | null;
  principal: ExecutionPrincipal;
  dispatch_depth: number;
  payload: TPayload;
}

export type HookEventName =
  | "page/after_save"
  | "content/before_save"
  | "content/after_save"
  | "content/after_delete"
  | "content/after_publish"
  | "content/after_unpublish"
  | "contact/after_submit"
  | "plugin/after_enable"
  | "plugin/after_disable"
  | "settings/after_save"
  | "theme/after_activate"
  | "auth/after_login"
  | "auth/login_failed"
  | "auth/after_logout"
  | "user/after_create"
  | "user/after_update"
  | "user/after_delete"
  | "customer/after_register"
  | "customer/after_login"
  | "customer/after_update"
  | "customer/after_delete"
  | "mail/after_send"
  | "mail/send_failed"
  | "content/after_trash"
  | "content/after_restore"
  | "media/after_upload"
  | "media/after_delete"
  | "taxonomy/after_save"
  | "taxonomy/after_delete";

export type FilterEventName =
  | "filter:content/prepare_save"
  | "filter:contact/before_submit"
  | "filter:seo/head"
  | "filter:entry/view"
  | "filter:render/head"
  | "filter:render/footer"
  | "filter:render/slot"
  | "filter:admin/login_slot"
  | "filter:admin/notices"
  | "filter:admin/shell_slot"
  | "filter:admin/row_actions"
  | "filter:auth/before_login"
  | "filter:customer/before_register"
  | "filter:mail/before_send"
  | "filter:content/render_html"
  | "filter:nav/menu_items"
  | "filter:media/before_upload"
  | "filter:taxonomy/prepare_save"
  | "filter:seo/robots_txt"
  | "filter:seo/sitemap_entries"
  | "filter:public/not_found";

export interface OdEntryRecord {
  id: number;
  type_key: string;
  slug: string;
  title: string;
  status: string;
  version: number;
  locale: string;
  parent_id?: number | null;
  menu_order?: number;
  updated_at?: string;
  values: Record<string, unknown>;
  term_ids: number[];
}

export type OdContentListSort =
  | "newest"
  | "oldest"
  | "title_asc"
  | "title_desc"
  | "menu_order"
  | "updated_desc";

export interface OdContentListParams {
  type_key: string;
  locale?: string;
  limit?: number;
  offset?: number;
  published_only?: boolean;
  taxonomy_key?: string;
  taxonomyKey?: string;
  term_slug?: string;
  termSlug?: string;
  search?: string;
  sort?: OdContentListSort;
  field_filters?: Record<string, string | number | boolean>;
  fieldFilters?: Record<string, string | number | boolean>;
}

export interface OdContentSaveParams {
  type_key: string;
  entry_id?: number;
  expected_version?: number;
  locale?: string;
  slug?: string;
  title?: string;
  values?: Record<string, unknown>;
  term_ids?: number[];
}

export interface OdContentDeleteParams {
  type_key: string;
  entry_id: number;
  expected_version: number;
}

export interface OdTaxonomyTerm {
  id: number;
  kind: string;
  slug: string;
  name: string;
  parent_id: number | null;
}

export interface OdMediaVariantView {
  spec: "thumbnail" | "medium" | "large" | "full";
  format: "jpeg" | "png" | "webp";
  width: number;
  height: number;
  byte_size: number;
  url: string;
}

export interface OdMediaAsset {
  id: string;
  filename: string;
  mime_type: string;
  kind: string;
  version: number;
  generation: number;
  content_sha256: string;
  url: string;
  thumbnail_url: string | null;
  width: number | null;
  height: number | null;
  alt: string | null;
  variants: OdMediaVariantView[];
  webp_srcset: string | null;
  fallback_srcset: string | null;
}

export interface OdHydratedMedia {
  id: string;
  version: number;
  url: string;
  thumbnail_url: string;
  alt: string;
  width: number | null;
  height: number | null;
  kind: string;
  variants: OdMediaVariantView[];
  webp_srcset: string | null;
  fallback_srcset: string | null;
}

export interface OdHydratedLink {
  url: string;
  label: string;
  target: "" | "_blank";
  rel: string;
  new_tab: boolean;
  nofollow: boolean;
}

export interface OdHydratedIcon {
  name: string;
}

export interface OdHydratedSpacing {
  top: number | null;
  right: number | null;
  bottom: number | null;
  left: number | null;
  css: string;
  classes: string;
}

export interface OdHydratedEntryRef {
  id: number;
  type_key: string;
  title: string;
  slug: string;
  url: string;
  cover_url: string | null;
  excerpt: string;
}

export interface OdHydratedTermRef {
  id: number;
  kind: string;
  name: string;
  slug: string;
  url: string;
  featured_image: OdHydratedMedia | null;
}

export type OdHydratedOptionValue =
  | string
  | number
  | boolean
  | null
  | string[]
  | OdHydratedMedia
  | OdHydratedMedia[]
  | OdHydratedLink
  | OdHydratedIcon
  | OdHydratedSpacing
  | OdHydratedEntryRef
  | OdHydratedEntryRef[]
  | OdHydratedTermRef
  | OdHydratedTermRef[]
  | { [key: string]: OdHydratedOptionValue }
  | Array<{ [key: string]: OdHydratedOptionValue }>;

export interface OdHttpRequestParams {
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD";
  url: string;
  headers?: Record<string, string>;
  body?: string;
  timeout_ms?: number;
}

export interface OdHttpResponse {
  status: number;
  headers: Record<string, string>;
  body: string;
}

export type OdStandardRenderSlotName =
  | "body_open"
  | "header_after"
  | "footer_before"
  | "entry_before_content"
  | "entry_after_content"
  | "archive_before_loop"
  | "shop_before_loop"
  | "shop_after_loop"
  | "product_before_summary"
  | "product_after_price"
  | "product_after_add_to_cart"
  | "product_after_summary"
  | "cart_before_items"
  | "cart_after_totals"
  | "checkout_before_submit"
  | "order_received_after"
  | (string & {});

export interface OdRenderPayload {
  slot?: OdStandardRenderSlotName;
  args?: unknown;
  route_kind: string;
  route_path?: string;
  locale: string;
  site: Record<string, unknown>;
  options: Record<string, unknown>;
  entry?: Record<string, unknown>;
  entries?: Record<string, unknown>[];
}

export type OdRenderResult =
  | null
  | undefined
  | string
  | {
      html?: string;
      styles?: string[];
      head_scripts?: string[];
    };

export interface OdCustomerView {
  id: number;
  email: string;
  display_name: string;
  status: "active" | "disabled" | string;
  email_verified: boolean;
  meta: Record<string, unknown>;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface OdCustomerCreateParams {
  email: string;
  password: string;
  display_name?: string;
  displayName?: string;
  meta?: Record<string, unknown>;
}

export interface OdCustomerUpdateParams {
  display_name?: string;
  displayName?: string;
  status?: "active" | "disabled";
  email_verified?: boolean;
  emailVerified?: boolean;
  meta?: Record<string, unknown>;
  merge_meta?: boolean;
  mergeMeta?: boolean;
}

export interface OdCustomerListParams {
  search?: string;
  status?: "active" | "disabled";
  limit?: number;
  offset?: number;
}

export interface OdCustomerListResult {
  items: OdCustomerView[];
  total: number;
}

export interface OdCommerceOrderView {
  id: number;
  order_number: string;
  customer_id: number | null;
  payment_status: "unpaid" | "pending" | "paid" | "partially_refunded" | "refunded" | "failed";
  fulfillment_status: "unfulfilled" | "processing" | "shipped" | "delivered" | "cancelled" | "returned";
  currency_code: string;
  subtotal_minor: number;
  discount_minor: number;
  shipping_minor: number;
  tax_minor: number;
  total_minor: number;
  payment_method: string;
  gateway_id: string | null;
  paid_at: string | null;
  tracking_number: string | null;
  tracking_url: string | null;
  created_at: string;
  updated_at: string;
}

export interface OdCommerceOrderItemView {
  id: number;
  entry_id: number | null;
  variant_id: number | null;
  product_title: string;
  variant_title: string | null;
  sku: string | null;
  qty: number;
  unit_price_minor: number;
  line_discount_minor: number;
  line_tax_minor: number;
  line_total_minor: number;
  requires_shipping: boolean;
  restocked_qty: number;
}

export interface OdCommerceOrderBundle {
  order: OdCommerceOrderView;
  items: OdCommerceOrderItemView[];
}

export interface OdCommerceMarkPaidParams {
  id?: number;
  orderNumber?: string;
  expectedAmountMinor: number;
  currencyCode?: string;
  gatewayId: string;
  transactionRef: string;
  note?: string;
}

export interface OdCommerceUpdateFulfillmentParams {
  id?: number;
  orderNumber?: string;
  status: "unfulfilled" | "processing" | "shipped" | "delivered" | "cancelled" | "returned";
  trackingNumber?: string | null;
  trackingUrl?: string | null;
  restock?: boolean;
  note?: string;
}

export interface OdCustomerVerifyPasswordResult {
  valid: boolean;
  customer: OdCustomerView | null;
}

export interface OdTemplateRenderResult {
  html: string;
  tier: string;
  template: string;
}

export interface OdAdminFrameContext {
  pluginId: string;
  csrfToken: string;
  role: string;
  apiBase: string;
  adminApiBase: string;
}

export interface OdRoutePayload {
  route_id: string;
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  path: string;
  subpath: string;
  mount?: "root" | "scoped";
  params: Record<string, string>;
  query: Record<string, string>;
  headers?: Record<string, string>;
  cookies?: Record<string, string>;
  customer?: OdCustomerView | null;
  body?: unknown;
  form?: Record<string, string>;
  raw_body?: string;
  signature_headers?: Record<string, string>;
  files?: OdUploadedFile[];
}

export interface OdUploadedFile {
  field: string;
  filename: string;
  content_type: string;
  size: number;
  upload_token: string;
  data_base64?: string;
}

export interface OdMediaUploadParams {
  upload_token?: string;
  uploadToken?: string;
  data_base64?: string;
  dataBase64?: string;
  filename?: string;
  content_type?: string;
  contentType?: string;
  title?: string;
  alt_text?: string;
  alt?: string;
}

export interface OdMediaDeleteParams {
  media_id: string;
  expected_generation: number;
  expected_version: number;
}

export interface OdTaxonomyCreateParams {
  kind: string;
  name: string;
  slug?: string;
  parent_id?: number;
  locale?: string;
  description?: string;
  sort_order?: number;
  featured_image_media_id?: string;
  values?: Record<string, unknown>;
}

export interface OdTaxonomyUpdateParams {
  id: number;
  expected_version: number;
  name?: string;
  slug?: string;
  parent_id?: number | null;
  description?: string;
  sort_order?: number;
  featured_image_media_id?: string | null;
  values?: Record<string, unknown>;
}

export interface OdTaxonomyDeleteParams {
  id: number;
  expected_version: number;
}

export interface OdPluginJobRecord {
  id: string;
  plugin_id: string;
  job_name: string;
  idempotency_key?: string | null;
  payload_json: string;
  enqueued_by_principal: ExecutionPrincipal;
  status: "pending" | "running" | "succeeded" | "failed";
  attempts: number;
  max_attempts: number;
  available_at: string;
  locked_at?: string | null;
  last_error?: string | null;
  created_at: string;
  updated_at: string;
}

export interface OdJobEnqueueOptions {
  idempotency_key?: string;
  idempotencyKey?: string;
  delay_secs?: number;
  delaySecs?: number;
  max_attempts?: number;
  maxAttempts?: number;
}

export interface OdJobEnqueueResult {
  job: OdPluginJobRecord;
  deduplicated: boolean;
}

export interface OdSetCookieOptions {
  name: string;
  value: string;
  path?: string;
  max_age?: number;
  maxAge?: number;
  http_only?: boolean;
  httpOnly?: boolean;
  secure?: boolean;
  same_site?: "Lax" | "Strict" | "None" | "lax" | "strict" | "none";
  sameSite?: "Lax" | "Strict" | "None" | "lax" | "strict" | "none";
}

export interface OdRouteResponse {
  status?: number;
  content_type?: string;
  layout?: "standalone" | "theme";
  headers?: Record<string, string>;
  cookies?: Array<string | OdSetCookieOptions>;
  redirect?: string;
  body?: string;
  body_base64?: string;
  template?: string;
  data?: Record<string, unknown>;
  json?: unknown;
  title?: string;
}

export interface OdDbQueryResult {
  columns: string[];
  rows: Array<Record<string, unknown>>;
}

export interface OdDbExecResult {
  rows_affected: number;
  last_insert_rowid: number;
}

export type OdDbBatchStatement =
  | string
  | {
      sql: string;
      params?: unknown[];
    };

export type OdDbStatementOutcome =
  | {
      kind: "rows";
      columns: string[];
      rows: Array<Record<string, unknown>>;
    }
  | {
      kind: "exec";
      rows_affected: number;
      last_insert_rowid: number;
    };

export interface OdMailSendParams {
  to: string;
  subject: string;
  text: string;
  html?: string;
  reply_to?: string;
  replyTo?: string;
}

export interface OdMailSendResult {
  sent?: boolean;
  queued?: boolean;
  provider?: string;
  [key: string]: unknown;
}

export type OdAdminLoginSlotMode =
  | "login"
  | "setup"
  | "forgot_password"
  | "reset_password"
  | "mfa";

export type OdAdminLoginSlotPosition = "before_form" | "after_form" | "footer";
export type OdAdminSlotTone = "info" | "success" | "warning" | "error";
export type OdAdminLoginSlotButtonVariant = "secondary" | "ghost";

export interface OdAdminLoginCredential {
  label: string;
  username: string;
  password?: string;
  role_badge?: string;
  allow_copy?: boolean;
  allow_quick_fill?: boolean;
}

export interface OdAdminLoginFact {
  label: string;
  value: string;
  copyable?: boolean;
}

export interface OdAdminSlotLink {
  label: string;
  href: string;
}

export interface OdAdminLoginSlotPayload {
  mode: OdAdminLoginSlotMode;
  locale: string;
  setup_required: boolean;
  password_reset_available: boolean;
  site: {
    title: string;
    tagline: string;
  };
}

export type OdAdminLoginSlotItem =
  | {
      kind: "callout";
      position?: OdAdminLoginSlotPosition;
      tone?: OdAdminSlotTone;
      title?: string;
      message?: string;
      credentials?: OdAdminLoginCredential[];
      facts?: OdAdminLoginFact[];
      link?: OdAdminSlotLink;
    }
  | {
      kind: "link_button";
      position?: OdAdminLoginSlotPosition;
      label: string;
      href: string;
      variant?: OdAdminLoginSlotButtonVariant;
    }
  | {
      kind: "text";
      position?: OdAdminLoginSlotPosition;
      text: string;
    };

export interface OdAdminNoticesPayload {
  view: string;
  type_key: string | null;
  role: "admin" | "editor";
  locale: string;
}

export interface OdAdminNoticeItem {
  id: string;
  tone?: OdAdminSlotTone;
  title?: string;
  message: string;
  views?: string[];
  dismissible?: boolean;
  link?: OdAdminSlotLink;
  action_id?: string;
  action_label?: string;
}

export type OdAdminShellSlotPosition = "topbar_start" | "topbar_end" | "sidebar_footer";
export type OdAdminShellSlotTone = "neutral" | "success" | "warning" | "danger";

export interface OdAdminShellSlotPayload {
  view: string;
  type_key: string | null;
  role: "admin" | "editor";
  locale: string;
}

export interface OdAdminShellSlotItem {
  id?: string;
  position: OdAdminShellSlotPosition;
  tone?: OdAdminShellSlotTone;
  label: string;
  tooltip?: string;
  href?: string;
}

export type OdAdminRowActionKind = "action" | "link";
export type OdAdminRowActionTone = "accent" | "muted" | "danger";

export interface OdAdminRowActionEntrySummary {
  id: number;
  slug: string;
  status: string;
  version: number;
}

export interface OdAdminRowActionsPayload {
  type_key: string;
  locale: string;
  role: "admin" | "editor";
  entries: OdAdminRowActionEntrySummary[];
}

export interface OdAdminRowActionDecl {
  id: string;
  label: string;
  kind: OdAdminRowActionKind;
  action_id?: string;
  href_template?: string;
  tone?: OdAdminRowActionTone;
  confirm_message?: string;
  applies_to_ids?: number[];
  when_status?: string[];
}

export type OdAuthGuardDecision =
  | { decision: "allow" }
  | { decision: "reject"; code?: string; message?: string };

export interface OdAuthBeforeLoginPayload {
  user_id: number;
  username: string;
  role: "admin" | "editor";
  totp_enabled: boolean;
  ip_address: string | null;
  user_agent: string | null;
}

export interface OdAuthAfterLoginPayload {
  user_id: number;
  username: string;
  role: "admin" | "editor";
  totp_enabled: boolean;
  totp_setup_required: boolean;
  method: "password" | "totp";
  ip_address: string | null;
  user_agent: string | null;
}

export interface OdAuthLoginFailedPayload {
  username_attempted: string | null;
  reason: "invalid_credentials" | "rejected_by_filter" | "invalid_2fa";
  ip_address: string | null;
  user_agent: string | null;
}

export interface OdAuthAfterLogoutPayload {
  user_id: number;
  username: string;
  role: "admin" | "editor";
}

export interface OdUserAfterCreatePayload {
  user_id: number;
  username: string;
  role: "admin" | "editor";
  email: string | null;
  actor_user_id: number | null;
}

export interface OdUserAfterUpdatePayload {
  user_id: number;
  username: string;
  role: "admin" | "editor";
  email: string | null;
  updated_fields: Array<"username" | "role" | "email" | "password">;
  actor_user_id: number | null;
}

export interface OdUserAfterDeletePayload {
  user_id: number;
  actor_user_id: number;
}

export interface OdCustomerBeforeRegisterPayload {
  email: string;
  display_name: string;
  meta: Record<string, unknown> | null;
  ip_address: string | null;
}

export interface OdCustomerAfterRegisterPayload {
  customer_id: number;
  email: string;
  display_name: string;
  status: string;
  email_verified: boolean;
  meta: Record<string, unknown>;
}

export interface OdCustomerAfterLoginPayload {
  customer_id: number;
  email: string;
  display_name: string;
  ip_address: string | null;
}

export interface OdCustomerAfterUpdatePayload {
  customer_id: number;
  email: string;
  display_name: string;
  status: string;
  email_verified: boolean;
  password_changed: boolean;
  actor_kind: "customer" | "admin";
}

export interface OdCustomerAfterDeletePayload {
  customer_id: number;
  actor_user_id: number;
}

export type OdMailCategory =
  | "smtp_test"
  | "auth_password_reset"
  | "contact_notification"
  | "commerce_order"
  | "plugin_mail";

export interface OdMailBeforeSendPayload {
  category: OdMailCategory;
  to: string;
  from: string | null;
  reply_to: string | null;
  subject: string;
  text: string | null;
  html: string | null;
  body_redacted: boolean;
  submission_id: number | null;
  order_id: number | null;
  plugin_id: string | null;
}

export type OdMailBeforeSendDecision =
  | {
      decision: "allow";
      to?: string;
      reply_to?: string;
      subject?: string;
      text?: string;
      html?: string;
    }
  | {
      decision: "suppress";
      handled?: boolean;
      reason?: string;
    };

export interface OdMailAfterSendPayload {
  category: OdMailCategory;
  provider: string;
  to: string;
  subject: string;
  suppressed: boolean;
  reason: string | null;
  body_redacted: boolean;
  text: string | null;
  html: string | null;
  submission_id: number | null;
  order_id: number | null;
  plugin_id: string | null;
}

export interface OdMailSendFailedPayload {
  category: OdMailCategory;
  provider: string;
  to: string;
  subject: string;
  diagnostic_code: string | null;
  error: string;
  submission_id: number | null;
  order_id: number | null;
  plugin_id: string | null;
}

export interface OdContentAfterTrashPayload {
  type_key: string;
  id: number;
  entry_id: number;
  version: number | null;
  locale: string;
  publication_before: string | null;
  publication_status: string | null;
  translation_group_id: string;
  trashed_at: string | null;
  detached_parent_id: number | null;
}

export interface OdContentAfterRestorePayload {
  type_key: string;
  id: number;
  entry_id: number;
  version: number | null;
  locale: string;
  publication_status: string | null;
  translation_group_id: string;
  published_at: string | null;
}

export interface OdContentRenderHtmlPayload {
  entry_id: number;
  type_key: string;
  version: number;
  locale: string;
  content_mode: "editor" | "builder";
  html: string;
}

export type OdContentRenderHtmlOutput = null | undefined | string | { html?: string | null };

export interface OdNavMenuItem {
  id?: number;
  label: string;
  url: string;
  is_external?: boolean;
  children?: OdNavMenuItem[];
}

export interface OdNavMenuItemsPayload {
  menu_id: number;
  menu_key: string;
  title: string;
  locale: string;
  is_customer_logged_in: boolean;
  items: OdNavMenuItem[];
}

export type OdNavMenuItemsOutput = null | undefined | OdNavMenuItem[] | { items?: OdNavMenuItem[] | null };

export interface OdMediaBeforeUploadPayload {
  operation: "upload" | "replace";
  media_id: string | null;
  kind: "image" | "video";
  filename: string;
  title: string | null;
  alt_text: string | null;
  mime_type: string;
  extension: string;
  byte_size: number;
  width: number | null;
  height: number | null;
  duration_ms: number | null;
  content_sha256: string;
  actor_user_id: number | null;
}

export type OdMediaBeforeUploadDecision =
  | null
  | undefined
  | { decision?: "allow"; filename?: string; title?: string; alt_text?: string }
  | { decision: "reject"; code?: string; message?: string };

export interface OdMediaAfterUploadPayload {
  operation: "upload" | "replace";
  media_id: string;
  kind: "image" | "video";
  filename: string;
  title: string | null;
  alt_text: string | null;
  mime_type: string;
  extension: string;
  byte_size: number;
  width: number;
  height: number;
  duration_ms: number | null;
  content_sha256: string;
  generation: number;
  version: number;
  deduplicated: boolean;
  actor_user_id: number | null;
}

export interface OdMediaAfterDeletePayload {
  media_id: string;
  kind: "image" | "video";
  filename: string;
  mime_type: string;
  byte_size: number;
  content_sha256: string;
  actor_user_id: number | null;
}

export interface OdTaxonomyPrepareSavePayload {
  operation: "create" | "update";
  term_id: number | null;
  kind: string;
  public: boolean;
  locale: string;
  name: string;
  slug: string;
  parent_id: number | null;
  description: string;
  sort_order: number;
  featured_image_media_id: string | null;
  candidate_values: Record<string, unknown>;
  actor_user_id: number;
}

export type OdTaxonomyPrepareSaveDecision =
  | null
  | undefined
  | {
      decision?: "allow";
      name?: string;
      slug?: string;
      description?: string;
      sort_order?: number;
      featured_image_media_id?: string | null;
      values_patch?: Record<string, unknown>;
    }
  | { decision: "reject"; code?: string; message?: string };

export interface OdTaxonomyAfterSavePayload {
  operation: "create" | "update";
  term_id: number;
  kind: string;
  public: boolean;
  locale: string;
  translation_group_id: string;
  name: string;
  slug: string;
  parent_id: number | null;
  sort_order: number;
  version: number;
  actor_user_id: number;
}

export interface OdTaxonomyAfterDeletePayload {
  term_id: number;
  kind: string;
  public: boolean;
  locale: string;
  translation_group_id: string;
  name: string;
  slug: string;
  parent_id: number | null;
  version: number;
  actor_user_id: number;
}

export interface OdSeoRobotsTxtPayload {
  text: string;
  indexing_enabled: boolean;
  public_origin: string | null;
}

export type OdSeoRobotsTxtOutput = null | undefined | string | { text?: string | null };

export interface OdSeoSitemapEntriesPayload {
  public_origin: string;
  default_locale: string;
  enabled_locales: string[];
}

export interface OdSeoSitemapEntry {
  path: string;
  lastmod?: string;
  changefreq?: "always" | "hourly" | "daily" | "weekly" | "monthly" | "yearly" | "never";
  priority?: number;
  locale?: string;
  label?: string;
  group?: string;
}

export type OdSeoSitemapEntriesOutput =
  | null
  | undefined
  | OdSeoSitemapEntry[]
  | { entries?: OdSeoSitemapEntry[] | null };

export interface OdPublicNotFoundPayload {
  method: string;
  path: string;
  raw_query: string | null;
  locale: string | null;
  origin_host: string;
}

export type OdPublicNotFoundDecision =
  | null
  | undefined
  | { decision: "pass" }
  | { decision: "redirect"; status?: 301 | 302 | 307 | 308; location: string };

export interface OdCustomFilterEnvelope<TValue = unknown, TContext = unknown>
  extends OdEnvelope<{
    value: TValue;
    context: TContext;
    emitter_plugin_id?: string;
  }> {}

export interface OdCartValidationItem {
  entry_id: number;
  product_slug: string;
  product_title: string;
  variant_id: number;
  variant_title: string;
  sku?: string | null;
  unit_price_minor: number;
  track_inventory: boolean;
  available_qty: number | null;
  existing_qty: number;
  requested_qty: number;
  proposed_qty: number;
}

export interface OdCartValidationSummary {
  line_count: number;
  total_items: number;
  subtotal_minor: number;
  currency_code: string;
}

export interface OdCartValidationContext {
  operation: "add" | "update";
  locale: string;
  customer_id: number | null;
  cart_exists: boolean;
  item: OdCartValidationItem;
  cart: OdCartValidationSummary;
}

export interface OdCartValidationDecision {
  valid: boolean;
  decision?: "allow" | "reject";
  code?: string;
  message?: string;
}

export interface OdCommerceOrderRefundedPayload {
  order_id: number;
  order_number: string;
  locale: string;
  customer_id: number | null;
  currency_code: string;
  total_minor: number;
  refunded_amount_minor: number;
  cumulative_refunded_minor: number;
  is_full_refund: boolean;
  payment_method: string;
  payment_status: string;
  fulfillment_status: string;
  restocked: boolean;
  note?: string | null;
  emitter_plugin_id?: string;
}

export interface OdCommerceLowStockPayload {
  entry_id: number;
  product_title: string;
  product_slug: string;
  locale: string;
  variant_id: number;
  variant_title: string;
  sku?: string | null;
  previous_stock: number;
  stock_qty: number;
  threshold: number;
  crossed_threshold: boolean;
  out_of_stock: boolean;
  reason: "checkout" | "admin_adjustment" | "quick_update" | "product_save";
  order_id?: number | null;
  order_number?: string | null;
  emitter_plugin_id?: string;
}

export interface OdCommerceReviewHookPayload {
  review_id: number;
  entry_id: number;
  product_title: string;
  product_slug: string;
  locale: string;
  customer_id: number | null;
  order_id: number | null;
  rating: number;
  author_name: string;
  title: string;
  body: string;
  verified_purchase: boolean;
  status: string;
  auto_approved: boolean;
  admin_reply?: string | null;
  created_at: string;
  emitter_plugin_id?: string;
}

export interface OpenDashHostApi {
  on(
    event: "commerce/order_refunded",
    handler: (env: OdEnvelope<OdCommerceOrderRefundedPayload>) => unknown,
    priority?: number
  ): void;
  on(
    event: "commerce/low_stock",
    handler: (env: OdEnvelope<OdCommerceLowStockPayload>) => unknown,
    priority?: number
  ): void;
  on(
    event: "commerce/review_submitted" | "commerce/review_approved",
    handler: (env: OdEnvelope<OdCommerceReviewHookPayload>) => unknown,
    priority?: number
  ): void;
  on<TPayload = Record<string, unknown>>(
    event: HookEventName | (string & {}),
    handler: (env: OdEnvelope<TPayload>) => unknown,
    priority?: number
  ): void;

  addFilter(
    filterName: "filter:commerce/cart_validation",
    handler: (
      decision: OdCartValidationDecision,
      context: OdCartValidationContext,
      env: OdCustomFilterEnvelope<OdCartValidationDecision, OdCartValidationContext>
    ) => OdCartValidationDecision | void | Promise<OdCartValidationDecision | void>,
    priority?: number
  ): void;
  addFilter<TPayload = Record<string, unknown>, TResult = unknown>(
    filterName: FilterEventName | (string & {}),
    handler: (env: OdEnvelope<TPayload>) => TResult,
    priority?: number
  ): void;

  addAction<TPayload = Record<string, unknown>>(
    actionId: string,
    handler: (env: OdEnvelope<TPayload>) => unknown
  ): void;

  addRoute(
    routeId: string,
    handler: (env: OdEnvelope<OdRoutePayload>) => OdRouteResponse | Promise<OdRouteResponse>
  ): void;

  onCron<TPayload = Record<string, unknown>>(
    jobId: string,
    handler: (env: OdEnvelope<TPayload>) => unknown | Promise<unknown>
  ): void;

  onJob<TPayload = unknown>(
    jobName: string,
    handler: (payload: TPayload, env: OdEnvelope) => unknown | Promise<unknown>
  ): void;

  emit(event: string, payload?: unknown): Record<string, unknown>;
  applyFilters<T = unknown>(filterName: string, value: T, context?: unknown): T;

  readonly kv: {
    get<T = unknown>(key: string): T | null;
    set(key: string, value: unknown): void;
    delete(key: string): { deleted: boolean };
    list(prefix?: string, limit?: number): { items: Array<{ key: string; value: unknown }> };
  };

  readonly content: {
    get(typeKey: string, entryId: number, locale?: string): { entry: OdEntryRecord | null };
    list(params: OdContentListParams): { items: OdEntryRecord[]; total: number };
    list(
      typeKey: string,
      opts?: Omit<OdContentListParams, "type_key">
    ): { items: OdEntryRecord[]; total: number };
    save(params: OdContentSaveParams): void;
    delete(params: OdContentDeleteParams): { staged: boolean; operation: "trash"; entry_id: number };
    trashGet(typeKey: string, entryId: number, locale?: string): { entry: Record<string, unknown> | null };
    trashList(
      params:
        | string
        | { type_key: string; locale?: string; limit?: number; offset?: number },
      opts?: { locale?: string; limit?: number; offset?: number }
    ): { items: Array<Record<string, unknown>>; total: number; limit: number; offset: number };
    restore(params: OdContentDeleteParams): { staged: boolean; operation: "restore"; entry_id: number };
    purge(params: OdContentDeleteParams): { staged: boolean; operation: "purge"; entry_id: number };
  };

  readonly taxonomy: {
    list(kind: string, locale?: string, limit?: number): { items: OdTaxonomyTerm[] };
    create(params: OdTaxonomyCreateParams): OdTaxonomyTerm;
    update(params: OdTaxonomyUpdateParams): OdTaxonomyTerm;
    delete(params: OdTaxonomyDeleteParams): { deleted: boolean; id: number };
  };

  readonly media: {
    get(mediaId: string): { media: OdMediaAsset | null };
    upload(params: OdMediaUploadParams): OdMediaAsset;
    delete(params: OdMediaDeleteParams): { deleted: boolean; media_id: string };
  };

  readonly jobs: {
    enqueue(jobName: string, payload?: unknown, opts?: OdJobEnqueueOptions): OdJobEnqueueResult;
    status(jobId: string): OdPluginJobRecord;
  };

  readonly site: {
    /**
     * Returns merged public global site options + active theme public options
     * hydrated to Unified Field Schema V1 shapes (`media`/`link`/`icon`/
     * `spacing`/`entry_ref`/`term_ref` objects and plain sanitized `richtext` HTML).
     */
    options(locale?: string): { options: Record<string, OdHydratedOptionValue> };
  };

  readonly settings: {
    get(): { settings: Record<string, unknown> };
  };

  readonly secret: {
    get(key: string): { value: string | null };
  };

  readonly http: {
    request(params: OdHttpRequestParams): OdHttpResponse;
  };
  readonly db: {
    query(sql: string, params?: unknown[]): OdDbQueryResult;
    queryOne(sql: string, params?: unknown[]): Record<string, unknown> | null;
    exec(sql: string, params?: unknown[]): OdDbExecResult;
    batch(statements: OdDbBatchStatement[]): OdDbStatementOutcome[];
  };
  readonly crypto: {
    sha256(data: string, encoding?: "hex" | "base64"): string;
    hmacSha256(key: string, data: string, encoding?: "hex" | "base64"): string;
    randomBytes(length?: number, encoding?: "hex" | "base64"): string;
    timingSafeEqual(a: string, b: string): boolean;
    hashPassword(password: string): string;
    verifyPassword(password: string, hash: string): boolean;
  };
  readonly mail: {
    send(params: OdMailSendParams): OdMailSendResult;
  };
  readonly customer: {
    get(idOrOpts: number | { id?: number; email?: string }): OdCustomerView | null;
    getByEmail(email: string): OdCustomerView | null;
    list(opts?: OdCustomerListParams): OdCustomerListResult;
    create(params: OdCustomerCreateParams): OdCustomerView;
    update(id: number, patch: OdCustomerUpdateParams): OdCustomerView;
    updateMeta(id: number, metaPatch: Record<string, unknown>, merge?: boolean): OdCustomerView;
    verifyPassword(email: string, password: string): OdCustomerVerifyPasswordResult;
  };
  readonly commerce: {
    getOrder(optsOrId: number | string | { id?: number; orderNumber?: string }): OdCommerceOrderBundle;
    markOrderPaid(params: OdCommerceMarkPaidParams): OdCommerceOrderBundle & { ok: true; idempotent: boolean };
    updateFulfillment(params: OdCommerceUpdateFulfillmentParams): OdCommerceOrderBundle & { ok: true; restocked: boolean };
    addOrderNote(params: { id?: number; orderNumber?: string; message: string }): { ok: true; order_id: number; event_id: number };
  };
  renderTemplate(name: string, data?: Record<string, unknown>): OdTemplateRenderResult;

  readonly log: {
    info(message: string): void;
    warn(message: string): void;
    error(message: string): void;
  };

  readonly i18n: {
    __(msgid: string, domain?: string, locale?: string): string;
    _x(msgid: string, context: string, domain?: string, locale?: string): string;
    _n(singular: string, plural: string, count: number, domain?: string, locale?: string): string;
    _nx(
      singular: string,
      plural: string,
      count: number,
      context: string,
      domain?: string,
      locale?: string
    ): string;
    batch(
      items: Array<{
        msgid: string;
        msgid_plural?: string;
        count?: number;
        context?: string;
        text_domain?: string;
        locale?: string;
      }>
    ): string[];
  };

  escapeHtml(text: string): string;
  escapeAttr(text: string): string;
}

declare global {
  const od: OpenDashHostApi;
}
