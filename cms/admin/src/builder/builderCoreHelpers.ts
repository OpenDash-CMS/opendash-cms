import type { BuilderDiagnostic } from '../api/builder.ts';
import type { TemplateDiagnostic } from '../api/client.ts';
import type { TemplateEditPolicy } from '../api/studio.ts';
import type { StudioMenuRequest } from '../studio/StudioBlockTree.tsx';
import type {
  BuilderContextTarget,
  BuilderDocument,
  BuilderViewport,
  StudioBuilderClipboard,
} from './document.ts';
import type { PolicySave } from './document/nodePolicy.ts';
import { allNodes } from './document.ts';

export type StudioBuilderView = 'tree' | 'properties' | 'add';

export interface BuilderEditorCoreProps {
  builderView: StudioBuilderView;
  onBuilderViewChange: (view: StudioBuilderView) => void;
  menuRequest?: StudioMenuRequest | null;
  onMenuRequestHandled?: () => void;
  canvasPickSeq?: number;
  openPatternSeq?: number;
  addTargetParentId: string | null;
  onAddTargetParentIdChange: (id: string | null) => void;
  clipboard: StudioBuilderClipboard | null;
  onClipboardChange: (value: StudioBuilderClipboard | null) => void;
  document: BuilderDocument;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onSavePolicy?: PolicySave;
  onChangeDocument: (next: BuilderDocument, nextSelected?: string | null, removedId?: string) => boolean;
  csrfToken: string | null;
  viewport: BuilderViewport;
  themeRevision: number;
  recentScopeKey?: string | null;
  contextTarget: BuilderContextTarget;
  contextTypeKey?: string | null;
  locale?: string | null;
  siteTimezone?: string;
  requiresContentSlot?: boolean;
  editPolicy?: TemplateEditPolicy | null;
  effectiveSources?: Record<string, unknown>;
  onEditPart?: (nodeId: string) => void;
  diagnostics?: BuilderDiagnostic[];
  templateDiagnostic?: TemplateDiagnostic | null;
  hadFreeformWrap?: boolean;
  hadRecovery?: boolean;
  disabled?: boolean;
  onMessage?: (text: string, failed?: boolean) => void;
  onApiError: (error: unknown, fallback: string) => void;
}

export function collectAncestorIds(document: BuilderDocument, nodeId: string): string[] {
  const byId = new Map(allNodes(document).map(entry => [entry.node.id, entry]));
  const ancestors: string[] = [];
  let parent = byId.get(nodeId)?.parentId ?? null;
  while (parent) {
    ancestors.push(parent);
    parent = byId.get(parent)?.parentId ?? null;
  }
  return ancestors;
}
