import { __ } from '../../i18n/index.tsx';

export function packSourceLabel(source: string): string {
  switch (source) {
    case 'embedded_core':
      return __('Embedded core');
    case 'package_bundled':
      return __('Bundled with package');
    case 'site_override':
      return __('Custom upload');
    case 'dev_overlay':
      return __('Developer overlay');
    default:
      return source;
  }
}
