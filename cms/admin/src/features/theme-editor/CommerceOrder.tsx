import { AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

type LayoutNode = { id: string; block_id: string; children?: LayoutNode[] };

export function CommerceOrder({ content, onChange }: { content: string; onChange: (s: string) => void }) {
  const { _x } = useI18n();
  let doc: { schema_version: number; blocks: LayoutNode[] };
  try {
    doc = JSON.parse(content);
  } catch {
    return null;
  }
  if (doc?.schema_version !== 1 || !Array.isArray(doc.blocks)) return null;
  function group(nodes: LayoutNode[], depth: number): React.ReactNode {
    if (depth > 8 || !nodes.every(n => typeof n?.id === 'string' && typeof n.block_id === 'string')) return null;
    function move(index: number, next: number) {
      [nodes[index], nodes[next]] = [nodes[next], nodes[index]];
      onChange(JSON.stringify(doc, null, 2));
    }
    return <ol className="space-y-1 pl-2">
      {nodes.map((node, i) => <li key={node.id}>
        <div className="flex items-center justify-between gap-2">
          <code className="break-all text-xs">{node.block_id}</code>
          {nodes.length > 1 && <div className="flex gap-1">
            <AdminButton size="sm" variant="secondary" disabled={!i} onClick={() => move(i, i - 1)}>{_x("Move up", "studio.move_up")}</AdminButton>
            <AdminButton size="sm" variant="secondary" disabled={i === nodes.length - 1} onClick={() => move(i, i + 1)}>{_x("Move down", "studio.move_down")}</AdminButton>
          </div>}
        </div>
        {Array.isArray(node.children) && group(node.children, depth + 1)}
      </li>)}
    </ol>;
  }
  return <div className="min-w-0 rounded-xl border border-zinc-200 p-3">{group(doc.blocks, 1)}</div>;
}
