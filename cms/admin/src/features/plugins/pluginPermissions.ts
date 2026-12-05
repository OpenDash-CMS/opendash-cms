import type { PluginSummary } from '../../types.ts';
import { __ } from '../../i18n/index.tsx';

function formatHookDecl(value: string | { event: string; priority?: number }): string {
  if (typeof value === 'string') return value;
  return value.priority != null ? `${value.event} (priority ${value.priority})` : value.event;
}

export function permissionDetails(plugin: PluginSummary): string[] {
  const permissions = plugin.permissions;
  return [
    ...(permissions?.sqlite ?? []).map(value => 'SQLite: ' + value),
    ...(permissions?.http ?? []).map(value => 'HTTP: ' + value),
    ...(permissions?.content_read ?? []).map(value => __("Read content: {{value1}}", { value1: value })),
    ...(permissions?.content_write ?? []).map(value => __("Write content: {{value1}}", { value1: value })),
    ...(permissions?.content_delete ?? []).map(value => __("Move content to Trash (recoverable): {{value1}}", { value1: value })),
    ...(permissions?.content_trash_read ?? []).map(value => __("Read Trash metadata: {{value1}}", { value1: value })),
    ...(permissions?.content_restore ?? []).map(value => __("Restore from Trash: {{value1}}", { value1: value })),
    ...(permissions?.content_purge ?? []).map(value => __("Permanently delete from Trash (Admin, irreversible): {{value1}}", { value1: value })),
    ...(permissions?.hooks ?? []).map(value => 'Hook: ' + formatHookDecl(value)),
    ...(permissions?.filters ?? []).map(value => 'Filter: ' + formatHookDecl(value)),
    ...(permissions?.routes ?? []).map(value => 'Route: ' + value),
    ...(permissions?.actions ?? []).map(value => 'Action: ' + value),
    ...(permissions?.env ?? []).map(value => 'Env: ' + value),
    ...(permissions?.admin_extensions ? ['Admin extensions'] : []),
    ...(permissions?.cron ? ['Cron'] : []),
    ...(permissions?.email ? ['Email'] : []),
    ...(plugin.public_assets ?? []).map(value => __("Public asset: {{value1}}", { value1: value })),
  ];
}
