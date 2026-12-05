#!/usr/bin/env node

// Synchronize the local CodeGraph index (`codegraph` CLI v1.6+) and verify canonical docs.
// Run from any directory: node cms/scripts/codegraph-index-docs.mjs [--list-sources]
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, realpathSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

export const FIXED_CORE_DOCS = [
  'docs/README.md',
  'docs/operations/live-main-demo.md',
  'docs/operations/storage-layout-migration.md',
  'docs/designs/README.md',
  'docs/designs/SITEMAP.md',
  'docs/product/PRODUCT_REQUIREMENTS.md',
  'docs/product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md',
  'docs/architecture/TECH_STACK.md',
  'docs/architecture/CMS_ARCHITECTURE.md',
];

/** List sorted `.md` files inside a workspace-relative directory. */
export function listMarkdownFiles(dirRel, filterFn = () => true, root = repoRoot) {
  const fullDir = join(root, ...dirRel.split('/'));
  if (!existsSync(fullDir)) return [];
  return readdirSync(fullDir)
    .filter((name) => name.endsWith('.md') && filterFn(name))
    .sort()
    .map((name) => `${dirRel}/${name}`);
}

/** Discover canonical product, architecture, contract, ADR, and design docs. */
export function discoverCanonicalDocs(root = repoRoot) {
  const contracts = listMarkdownFiles('docs/contracts', () => true, root);
  const decisions = listMarkdownFiles('docs/decisions', (n) => n.startsWith('ADR-'), root);
  const designs = listMarkdownFiles(
    'docs/designs',
    (n) => n !== 'README.md' && n !== 'SITEMAP.md',
    root,
  );
  return [...new Set([...FIXED_CORE_DOCS, ...contracts, ...decisions, ...designs])];
}

/** Return true when CodeGraph SQLite index has been initialized for `root`. */
export function hasCodegraphIndex(root = repoRoot) {
  return existsSync(join(root, '.codegraph', 'codegraph.db'));
}

function isWindowsShellShim(binPath) {
  return process.platform === 'win32' && /\.(cmd|bat)$/i.test(binPath);
}

/** Resolve installed CodeGraph CLI (`codegraph` v1.6+) across macOS, Linux, and Windows. */
export function resolveCodegraphCli() {
  const envBin = process.env.CODEGRAPH_BIN?.trim();
  if (envBin && existsSync(envBin)) {
    return { bin: envBin, useShell: isWindowsShellShim(envBin) };
  }

  const names = process.platform === 'win32'
    ? ['codegraph.exe', 'codegraph.cmd', 'codegraph.bat', 'codegraph']
    : ['codegraph'];
  const pathDirs = (process.env.PATH || '').split(delimiter).filter(Boolean);
  for (const dir of pathDirs) {
    for (const name of names) {
      const candidate = join(dir, name);
      if (existsSync(candidate)) {
        return { bin: candidate, useShell: isWindowsShellShim(candidate) };
      }
    }
  }

  if (process.platform !== 'win32') {
    const localBin = join(homedir(), '.local', 'bin', 'codegraph');
    if (existsSync(localBin)) {
      return { bin: localBin, useShell: false };
    }
  }

  return null;
}

/** Resolve legacy `@astudioplus/codegraph-mcp` binary only when `CODEGRAPH_ENGINE_PATH` is explicitly set. */
export function resolveLegacyEngine() {
  const explicit = process.env.CODEGRAPH_ENGINE_PATH?.trim();
  if (explicit && existsSync(explicit)) {
    return explicit;
  }
  return null;
}

function quoteCmdArg(value) {
  const str = String(value);
  return /[\s"&|<>^()]/.test(str) ? `"${str.replace(/"/g, '""')}"` : str;
}

/** Execute CodeGraph CLI with safe argument handling across platforms. */
export function runCodegraphCli(cli, args, { cwd = repoRoot, timeout = 60_000, stdio = 'inherit' } = {}) {
  const cmd = cli.useShell ? quoteCmdArg(cli.bin) : cli.bin;
  const cmdArgs = cli.useShell ? args.map(quoteCmdArg) : args;
  return spawnSync(cmd, cmdArgs, {
    cwd,
    encoding: 'utf8',
    shell: cli.useShell,
    windowsHide: true,
    timeout,
    stdio,
    maxBuffer: 16 * 1024 * 1024,
  });
}

function runLegacyMarkdownIndex(engine, sources) {
  for (const source of sources) {
    const file = join(repoRoot, ...source.split('/'));
    const result = spawnSync(engine, [
      '--workspace', repoRoot,
      '--embedding-model', 'static',
      '--exclude', 'database', '--exclude', 'uploads',
      '--run-tool', 'codegraph_index_markdown',
      '--tool-args', JSON.stringify({ path: file }),
    ], {
      cwd: repoRoot,
      encoding: 'utf8',
      env: { ...process.env, CODEGRAPH_TELEMETRY: 'off' },
      windowsHide: true,
      timeout: 45_000,
      maxBuffer: 8 * 1024 * 1024,
    });

    if (result.error || result.status !== 0) {
      console.error(`CodeGraph failed for ${source}: ${result.error?.message || result.stderr?.trim() || `exit ${result.status}`}`);
      process.exitCode = 1;
      continue;
    }

    const indexed = JSON.parse(result.stdout);
    console.log(`${source}: ${indexed.chunks?.length ?? 0} chunks indexed`);
  }
}

function main() {
  const sources = discoverCanonicalDocs(repoRoot);
  const listOnly = process.argv.includes('--list-sources');

  let missing = 0;
  for (const source of sources) {
    const exists = existsSync(join(repoRoot, ...source.split('/')));
    if (listOnly) {
      console.log(`${exists ? 'OK' : 'MISSING'} ${source}`);
    } else if (!exists) {
      console.error(`MISSING ${source}`);
    }
    if (!exists) missing += 1;
  }

  if (missing > 0) {
    process.exit(1);
  }
  if (listOnly) {
    process.exit(0);
  }

  console.log(`Canonical docs verified: ${sources.length} files`);

  const cli = resolveCodegraphCli();
  if (cli) {
    const hasIndex = hasCodegraphIndex(repoRoot);
    const args = hasIndex ? ['sync', repoRoot] : ['init', '-y', repoRoot];
    console.log(`Running: codegraph ${hasIndex ? 'sync' : 'init -y'} .`);
    const result = runCodegraphCli(cli, args, { cwd: repoRoot, timeout: 180_000, stdio: 'inherit' });
    if (result.error) {
      console.error(`Failed to launch CodeGraph CLI: ${result.error.message}`);
      process.exit(1);
    }
    process.exit(result.status ?? 1);
  }

  const legacyEngine = resolveLegacyEngine();
  if (legacyEngine) {
    runLegacyMarkdownIndex(legacyEngine, sources);
    return;
  }

  console.error(
    'CodeGraph CLI (`codegraph`) was not found on PATH. Install CodeGraph CLI (`codegraph init -y` / `codegraph sync`) or set CODEGRAPH_BIN (legacy fallback: CODEGRAPH_ENGINE_PATH).',
  );
  process.exit(1);
}

try {
  if (process.argv[1] && realpathSync(resolve(process.argv[1])) === realpathSync(fileURLToPath(import.meta.url))) {
    main();
  }
} catch {
  // Ignore when loaded without an addressable argv[1] entry path.
}
