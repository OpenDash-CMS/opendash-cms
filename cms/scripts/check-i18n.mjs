#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { auditI18n } from './i18n-inventory.mjs';
const args = process.argv.slice(2);
let strict = false, output;
for (let i = 0; i < args.length; i++) {
  if (args[i] === '--strict') strict = true;
  else if (args[i] === '--output' && args[i + 1]) output = args[++i];
  else if (args[i] === '--help') { console.log('check-i18n.mjs [--strict] [--output report.json]'); process.exit(0); }
  else { console.error(`Unknown or incomplete argument: ${args[i]}`); process.exit(2); }
}
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const report = auditI18n(root);
if (output) fs.writeFileSync(output, JSON.stringify(report, null, 2) + '\n');
for (const failure of report.failures.slice(0, 60)) console.error(failure);
console.log(JSON.stringify({ mode: strict ? 'strict' : 'report', ...report.counts }));
if (report.invalid.length || strict && report.failures.length) process.exit(1);
