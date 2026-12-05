#!/usr/bin/env node

// Query OpenDash CMS via CodeGraph CLI (`codegraph` v1.6+) and zero-dep canonical doc search.
// Examples:
//   node cms/scripts/codegraph-query.mjs status
//   node cms/scripts/codegraph-query.mjs explore "customer session"
//   node cms/scripts/codegraph-query.mjs symbol HookDispatcher
//   node cms/scripts/codegraph-query.mjs callers dispatch cms/crates/opendash-server/src/plugin/
//   node cms/scripts/codegraph-query.mjs docs "plugin ABI"
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { isAbsolute, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import {
  discoverCanonicalDocs,
  hasCodegraphIndex,
  listMarkdownFiles,
  repoRoot,
  resolveCodegraphCli,
  resolveLegacyEngine,
  runCodegraphCli,
} from './codegraph-index-docs.mjs';

const USAGE =
  'Usage: codegraph-query.mjs <status|explore <query...>|symbol <query...>|callers <symbol> [file]|callees <symbol> [file]|impact <symbol>|node <symbol-or-file>|callgraph <symbol-or-file>|entrypoints|docs <query...>>';

function searchCanonicalDocs(queryText) {
  const needle = queryText.trim().toLowerCase();
  const docFiles = [
    ...new Set([
      ...discoverCanonicalDocs(repoRoot),
      ...listMarkdownFiles('docs/product', () => true, repoRoot),
      ...listMarkdownFiles('docs/architecture', () => true, repoRoot),
    ]),
  ];

  const matches = [];
  for (const relPath of docFiles) {
    const absPath = join(repoRoot, ...relPath.split('/'));
    if (!existsSync(absPath)) continue;
    const lines = readFileSync(absPath, 'utf8').split(/\r?\n/);
    for (let i = 0; i < lines.length; i += 1) {
      if (lines[i].toLowerCase().includes(needle)) {
        const snippet = lines[i].trim().slice(0, 180);
        matches.push(`${relPath}:${i + 1}: ${snippet}`);
        if (matches.length >= 40) {
          console.log(matches.join('\n'));
          return 0;
        }
      }
    }
  }

  if (matches.length === 0) {
    console.log('No documentation matches found.');
  } else {
    console.log(matches.join('\n'));
  }
  return 0;
}

function isRepoFile(target) {
  if (!target) return false;
  const candidate = isAbsolute(target) ? target : resolve(repoRoot, target);
  return existsSync(candidate);
}

function buildCliArgs(mode, args) {
  switch (mode) {
    case 'status':
      return ['status', repoRoot];
    case 'explore':
      return args.length ? ['explore', '-p', repoRoot, ...args] : null;
    case 'symbol':
      return args.length ? ['query', '-p', repoRoot, args.join(' ')] : null;
    case 'callers':
    case 'callees': {
      if (!args[0]) return null;
      const out = [mode, '-p', repoRoot, args[0]];
      if (args[1] && !/^\d+$/.test(args[1])) {
        out.push('-f', args[1]);
      }
      return out;
    }
    case 'impact':
      return args[0] ? ['impact', '-p', repoRoot, args[0]] : null;
    case 'node': {
      if (!args[0]) return null;
      return isRepoFile(args[0])
        ? ['node', '-p', repoRoot, '-f', args[0]]
        : ['node', '-p', repoRoot, args[0]];
    }
    case 'callgraph': {
      if (!args[0]) return null;
      return isRepoFile(args[0])
        ? ['node', '-p', repoRoot, '-f', args[0], '--symbols-only']
        : ['impact', '-p', repoRoot, args[0]];
    }
    case 'entrypoints':
      return ['files', '-p', repoRoot];
    default:
      return null;
  }
}

function runLegacyQuery(engine, mode, args) {
  const fileUri = (filename) =>
    pathToFileURL(isAbsolute(filename) ? filename : join(repoRoot, filename)).href;
  let tool;
  let params;

  switch (mode) {
    case 'symbol':
      tool = 'codegraph_symbol_search';
      params = { query: args.join(' '), limit: 10 };
      break;
    case 'callgraph':
    case 'callers':
    case 'callees': {
      const line = Number(args[1]);
      if (!args[0] || !Number.isInteger(line) || line < 1) break;
      tool = {
        callgraph: 'codegraph_get_call_graph',
        callers: 'codegraph_get_callers',
        callees: 'codegraph_get_callees',
      }[mode];
      params = { uri: fileUri(args[0]), line, depth: 2 };
      break;
    }
    case 'docs':
      tool = 'codegraph_search_docs';
      params = { query: args.join(' ') };
      break;
    case 'entrypoints':
      tool = 'codegraph_find_entry_points';
      params = {};
      break;
    default:
      break;
  }

  if (!tool) {
    console.error(USAGE);
    return 2;
  }

  const result = spawnSync(engine, [
    '--workspace', repoRoot,
    '--embedding-model', 'static',
    '--exclude', 'database', '--exclude', 'uploads',
    '--run-tool', tool,
    '--tool-args', JSON.stringify(params),
  ], {
    cwd: repoRoot,
    encoding: 'utf8',
    env: { ...process.env, CODEGRAPH_TELEMETRY: 'off' },
    windowsHide: true,
    timeout: 45_000,
    maxBuffer: 8 * 1024 * 1024,
  });

  if (result.error || result.status !== 0) {
    console.error(result.error?.message || result.stderr?.trim() || `CodeGraph exited ${result.status}`);
    return result.status || 1;
  }
  process.stdout.write(result.stdout);
  return 0;
}

const [mode, ...args] = process.argv.slice(2);
if (!mode) {
  console.error(USAGE);
  process.exit(2);
}

if (mode === 'docs') {
  const queryText = args.join(' ').trim();
  if (!queryText) {
    console.error(USAGE);
    process.exit(2);
  }
  process.exit(searchCanonicalDocs(queryText));
}

const cliArgs = buildCliArgs(mode, args);
if (!cliArgs) {
  console.error(USAGE);
  process.exit(2);
}

const cli = resolveCodegraphCli();
if (cli) {
  if (mode !== 'status' && !hasCodegraphIndex(repoRoot)) {
    console.error(
      `CodeGraph index not found at ${join(repoRoot, '.codegraph', 'codegraph.db')}. Run "codegraph init -y" or "node cms/scripts/codegraph-index-docs.mjs" first.`,
    );
    process.exit(1);
  }
  const result = runCodegraphCli(cli, cliArgs, { cwd: repoRoot, timeout: 60_000, stdio: 'inherit' });
  if (result.error) {
    console.error(`Failed to launch CodeGraph CLI: ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status ?? 1);
}

const legacyEngine = resolveLegacyEngine();
if (legacyEngine) {
  process.exit(runLegacyQuery(legacyEngine, mode, args));
}

console.error(
  'CodeGraph CLI (`codegraph`) was not found on PATH. Install CodeGraph CLI (`codegraph init -y` / `codegraph sync`) or set CODEGRAPH_BIN (legacy fallback: CODEGRAPH_ENGINE_PATH).',
);
process.exit(1);
