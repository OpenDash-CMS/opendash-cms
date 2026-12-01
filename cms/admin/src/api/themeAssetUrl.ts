const READABLE_THEME_ASSET = /^\/themes\/[a-z0-9_-]{1,64}\/assets\/((?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.([a-zA-Z0-9]+))$/;
const THEME_ASSET_EXTENSIONS = new Set([
  'css', 'txt', 'js', 'mjs', 'svg', 'png', 'jpg', 'jpeg', 'webp', 'gif', 'avif', 'ico',
  'webmanifest', 'mp4', 'webm', 'json', 'map', 'woff2', 'woff', 'ttf', 'otf',
]);

export function isReadableThemeAssetPath(path: string): boolean {
  const match = READABLE_THEME_ASSET.exec(path);
  return match !== null && match[1].length <= 240 && !match[1].includes('..')
    && THEME_ASSET_EXTENSIONS.has(match[2].toLowerCase());
}

export function isThemeAssetPath(path: string | null | undefined): path is string {
  return typeof path === 'string' && (path.startsWith('/theme/') || isReadableThemeAssetPath(path));
}
