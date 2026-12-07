import { __, N__ } from './index.tsx';
const statusLabels: Record<string, string> = {
  pending: N__('Pending'), applied: N__('Applied'), accepted: N__('Accepted'), dismissed: N__('Dismissed'),
  rejected: N__('Rejected'), stale: N__('Stale'), expired: N__('Expired'), invalidated: N__('Invalidated'),
  sending: N__('Sending'), sent: N__('Sent'), unknown: N__('Unknown'), disabled: N__('Disabled'),
  queued: N__('Queued'), running: N__('Running'), succeeded: N__('Succeeded'), failed: N__('Failed'),
  cancelled: N__('Cancelled'), interrupted: N__('Interrupted'),
  main_top: N__('Above content'), main_primary: N__('Main content'), main_bottom: N__('Below content'),
  sidebar: N__('Sidebar'), header_bar: N__('Header bar'),
  none: N__('None'), standard: N__('Standard'), large: N__('Large'),
  info: N__('Information'), warning: N__('Warning'), neutral: N__('Neutral'),
  draft: N__('Draft'), published: N__('Published'),
  content: N__('Content'), term: N__('Term'), options_page: N__('Options page'),
  core: N__('Core'), user: N__('User'), theme: N__('Theme'), plugin: N__('Plugin'),
  provider_inactive: N__('Provider inactive'), withdrawn: N__('Withdrawn'),
  editor: N__('Editor'), admin: N__('Admin'),
  settings: N__('Settings'), system: N__('System'), appearance: N__('Appearance'), top_level: N__('Top-level'),
};
const seoFields: Record<string, string> = {
  title: N__('SEO title'), description: N__('SEO description'), og_image_id: N__('Open Graph image'),
  canonical_url: N__('Canonical URL'), focus_keywords: N__('Focus keywords'), robots: N__('Robots'), noindex: N__('No indexing'),
};
export function enumLabel(value: string): string { return statusLabels[value] ? __(statusLabels[value]) : value; }
export function seoFieldLabel(value: string): string { return seoFields[value] ? __(seoFields[value]) : value; }
