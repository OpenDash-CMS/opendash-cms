// The inventory is a preorder stream. Keep only the open ancestry and totals.
type Row = { row_type: 'target' | 'block' | 'reference'; data: Record<string, unknown> };
type Totals = { targets: number; blocks: number; references: number };
export interface AuditReport {
  theme: { theme_id: string; revision_id: string; active: boolean; digest: string };
  counts: { documents: number; errors: number; warnings: number };
  status: 'pass' | 'review' | 'fail';
  truncated: boolean;
  diagnostics_omitted: number;
  checks: Record<string, { status: string; checked: number }>;
  diagnostics: Array<{ code: string; target: string; path: string; message: string }>;
  editability: {
    version: number;
    snapshot: string;
    start: number;
    next_cursor: string | null;
    rows: Row[];
    scanned: Totals;
    scan_interrupted: boolean;
  };
}
const kinds = ['entry', 'term', 'media', 'menu_key', 'pattern', 'contact_form'];
const policy = ['none', 'structure', 'locked'];
function check(value: unknown): asserts value {
  if (!value) throw new Error('invalid_inventory');
}
export class AuditPages {
  snapshot = '';
  readonly pages: { cursor: string | null; start: number; length: number }[] = [];
  verifyPage(report: AuditReport, index: number) {
    const expected = this.pages[index];
    const p = report.editability;
    check(
      expected &&
        p.version === 2 &&
        p.snapshot === this.snapshot &&
        p.start === expected.start &&
        p.rows.length === expected.length &&
        p.next_cursor === (this.pages[index + 1]?.cursor ?? this.cursor),
    );
  }
  cursor: string | null = null;
  counts: Totals = { targets: 0, blocks: 0, references: 0 };
  refs: Record<string, number> = {};
  named = 0;
  protectedCount = 0;
  opaque = 0;
  private target = '';
  private remaining = 0;
  private position = 0;
  private ancestry: { path: string; level: number }[] = [];
  private totals = '';
  accept(report: AuditReport) {
    const p = report.editability;
    check(
      p.version === 2 && typeof p.scan_interrupted === 'boolean' && typeof report.truncated === 'boolean',
    );
    check(typeof p.snapshot === 'string' && /^[0-9a-f]{64}$/.test(p.snapshot) && p.start === this.position);
    const signature = JSON.stringify([
      p.scanned,
      report.theme,
      report.counts,
      report.status,
      report.truncated,
      p.scan_interrupted,
    ]);
    check(!p.scan_interrupted || report.truncated);
    check(
      ['pass', 'fail', 'review'].includes(report.status) && !(report.truncated && report.status === 'pass'),
    );
    if (this.snapshot) check(p.snapshot === this.snapshot && this.totals === signature && this.cursor);
    this.snapshot = p.snapshot;
    this.totals = signature;
    const n = { targets: 0, blocks: 0, references: 0 };
    for (const { row_type: type, data: d } of p.rows) {
      check(
        typeof d.target === 'string' &&
          d.target &&
          ['source', 'overrides', 'documents'].includes(String(d.check)),
      );
      const key = d.check + '|' + d.target;
      if (type === 'target') {
        check(this.remaining === 0 && Number.isSafeInteger(d.block_count) && Number(d.block_count) >= 0);
        this.target = key;
        this.remaining = Number(d.block_count);
        this.ancestry = [];
        n.targets++;
      } else if (type === 'block') {
        check(key === this.target && this.remaining > 0 && typeof d.path === 'string');
        const path = d.path;
        check(/^blocks\[\d+\](\.children\[\d+\])*$/.test(path));
        const depth = path.split('.children').length - 1;
        check(depth <= this.ancestry.length);
        this.ancestry.length = depth;
        const parent = this.ancestry.at(-1);
        if (parent) check(path.startsWith(parent.path + '.children['));
        const level = policy.indexOf(String(d.local_policy));
        const inherited = parent?.level ?? 0;
        check(
          level >= 0 &&
            d.inherited_policy === policy[inherited] &&
            d.effective_policy === policy[Math.max(level, inherited)],
        );
        check(
          typeof d.named === 'boolean' &&
            typeof d.opaque === 'boolean' &&
            typeof d.protected_descendant === 'boolean',
        );
        this.ancestry.push({ path, level: Math.max(level, inherited) });
        this.named += Number(d.named);
        this.opaque += Number(d.opaque);
        this.protectedCount += Number(d.effective_policy !== 'none');
        this.remaining--;
        n.blocks++;
      } else {
        const k = String(d.kind);
        check(type === 'reference' && this.target === key && kinds.includes(k) && this.ancestry.length);
        check(
          this.ancestry.at(-1)?.path === d.block_path &&
            typeof d.path === 'string' &&
            d.path.startsWith(d.block_path + '.props.'),
        );
        this.refs[k] = (this.refs[k] ?? 0) + 1;
        n.references++;
      }
    }
    check(n.targets <= 200 && n.blocks <= 500 && n.references <= 500);
    this.pages.push({ cursor: this.cursor, start: this.position, length: p.rows.length });
    this.position += p.rows.length;
    this.cursor = p.next_cursor;
    check(
      this.cursor === null ||
        (typeof this.cursor === 'string' &&
          this.cursor.length > 0 &&
          this.cursor.length < 256 &&
          !this.pages.some((page) => page.cursor === this.cursor) &&
          p.rows.length > 0),
    );
    let outstanding = 0;
    for (const key of ['targets', 'blocks', 'references'] as const) {
      this.counts[key] += n[key];
      check(Number.isSafeInteger(p.scanned[key]) && p.scanned[key] >= this.counts[key]);
      outstanding += p.scanned[key] - this.counts[key];
    }
    check(this.cursor ? outstanding > 0 : !outstanding && !this.remaining);
  }
}
