import { allNodes, type BuilderDocument } from '../builder/document.ts';
import type { TemplateEditIssue, TemplateEditPolicy } from '../api/studio.ts';

/** Fast semantic parity for every local mutation. The server repeats full catalog/graph validation. */
export function validateStudioTemplate(document: BuilderDocument, policy: TemplateEditPolicy): TemplateEditIssue[] {
  const issues: TemplateEditIssue[] = [];
  const add = (code: string, node_id: string | null, message_key: string) => issues.push({ code, node_id,
    field_path: null, blocking: true, message_key, message_params: [] });
  const nodes = allNodes(document);
  const slots = nodes.filter(({ node }) => node.block_id === 'core/entry-content');
  const valid = policy.entry_content_rule === 'required_or_entry_block' ? slots.length === 1
    : policy.entry_content_rule === 'optional_max_one' ? slots.length <= 1 : slots.length === 0;
  if (!valid) add('template_content_slot_invalid', slots[0]?.node.id ?? null, 'The content block does not match this template.');
  if (nodes.length > policy.max_nodes || nodes.some(node => node.depth > policy.max_depth)
    || new TextEncoder().encode(JSON.stringify(document)).length > policy.max_bytes) {
    add('template_document_invalid', null, 'Builder exceeds its size or depth limit.');
  }
  for (const { node, parentId } of nodes) {
    if (node.block_id === 'core/section') {
      const tag = String(node.props?.tag ?? 'section');
      if (!policy.allowed_root_tags.includes(tag) || (parentId !== null && tag !== 'section')) {
        add('template_landmark_invalid', node.id, 'This landmark is not allowed in this template.');
      }
    }
    if (node.block_id === 'core/entry-field' && ['body', 'content'].includes(String(node.props?.field_key))) {
      add('template_body_field_forbidden', node.id, 'Use the Entry Content block for the entry body.');
    }
  }
  return issues;
}
