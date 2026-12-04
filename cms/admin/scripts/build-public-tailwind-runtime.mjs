/**
 * Offline Tailwind CSS v4 Browser Runtime builder for `/assets/opendash-tailwind-runtime.js`.
 * Bundles tailwindcss@4.1.17 + virtual stylesheets + OpenDash base styles with esbuild.
 */
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import esbuild from 'esbuild';

const adminDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(adminDir, '../..');
const entryFile = join(adminDir, 'src/public-tailwind-runtime/index.ts');
const targetFile = join(
  repoRoot,
  'cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js',
);

const MAX_GZIP_BYTES = 350 * 1024;
const VIRTUAL_ID = 'virtual:od-tailwind-assets';

async function loadVirtualAssets() {
  const twRoot = join(adminDir, 'node_modules/tailwindcss');
  const [indexCss, themeCss, preflightCss, utilitiesCss, publicCss] = await Promise.all([
    readFile(join(twRoot, 'index.css'), 'utf8'),
    readFile(join(twRoot, 'theme.css'), 'utf8'),
    readFile(join(twRoot, 'preflight.css'), 'utf8'),
    readFile(join(twRoot, 'utilities.css'), 'utf8'),
    readFile(join(adminDir, 'src/tailwind-public.css'), 'utf8'),
  ]);

  const baseCss = publicCss
    .replace(/^\s*@import\s+[^;]+;\s*$/gm, '')
    .replace(/^\s*@source\s+[^;]+;\s*$/gm, '')
    .trim();

  const virtualSheets = {
    tailwindcss: indexCss,
    'tailwindcss/index.css': indexCss,
    'index.css': indexCss,
    'tailwindcss/theme.css': themeCss,
    'theme.css': themeCss,
    'tailwindcss/preflight.css': preflightCss,
    'preflight.css': preflightCss,
    'tailwindcss/utilities.css': utilitiesCss,
    'utilities.css': utilitiesCss,
  };

  return { virtualSheets, baseCss };
}

async function main() {
  const { virtualSheets, baseCss } = await loadVirtualAssets();

  const result = await esbuild.build({
    entryPoints: [entryFile],
    bundle: true,
    minify: true,
    platform: 'browser',
    format: 'iife',
    target: 'es2020',
    define: {
      'process.env.NODE_ENV': '"production"',
    },
    write: false,
    plugins: [
      {
        name: 'od-tailwind-virtual-assets',
        setup(build) {
          build.onResolve({ filter: /^virtual:od-tailwind-assets$/ }, () => ({
            path: VIRTUAL_ID,
            namespace: 'od-tw-virtual',
          }));
          build.onLoad({ filter: /.*/, namespace: 'od-tw-virtual' }, () => ({
            contents: `export const VIRTUAL_STYLESHEETS = ${JSON.stringify(virtualSheets)};\nexport const OPENDASH_BASE_CSS = ${JSON.stringify(baseCss)};\n`,
            loader: 'js',
          }));
        },
      },
    ],
  });

  const code = result.outputFiles[0].text.trim() + '\n';
  const rawBytes = Buffer.byteLength(code, 'utf8');
  const gzipBytes = gzipSync(code, { level: 9 }).length;
  if (gzipBytes >= MAX_GZIP_BYTES) {
    throw new Error(
      `opendash-tailwind-runtime.js gzip size (${gzipBytes} B) exceeded limit (${MAX_GZIP_BYTES} B)`,
    );
  }

  await mkdir(dirname(targetFile), { recursive: true });
  await writeFile(targetFile, code, 'utf8');
  process.stdout.write(
    `Built ${targetFile} (${rawBytes} raw B, ${gzipBytes} gzip B)\n`,
  );
}

await main();
