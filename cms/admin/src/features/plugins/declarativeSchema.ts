import { __ } from '../../i18n/index.tsx';
export const UI_SCHEMA_VERSION = 1;
export const MAX_UI_SCREENS = 20;
export const MAX_UI_DEPTH = 8;
export const MAX_UI_NODES = 200;
export const MAX_UI_PAGE_SIZE = 100;

export type UiScalar = string | number | boolean | null;
export type UiRow = Record<string, UiScalar>;
export type UiDraftValue = string | number | boolean;

export type UiNodeKind = 'form' | 'table' | 'list' | 'tabs' | 'button' | 'field';
export type UiFieldType = 'text' | 'textarea' | 'number' | 'checkbox' | 'select';

export interface UiNode {
  kind: UiNodeKind;
  id: string;
  label?: string | null;
  field_type?: UiFieldType | null;
  action_id?: string | null;
  page_size?: number | null;
  columns?: string[];
  rows?: UiRow[];
  data_action?: string | null;
  options?: string[];
  children?: UiNode[];
}

export interface UiScreen {
  id: string;
  title: string;
  nodes: UiNode[];
}

export interface DeclarativeUiSchemaV1 {
  plugin_id: string;
  schema_version: number;
  screens: UiScreen[];
}

const ALLOWED_KINDS = new Set<string>(['form', 'table', 'list', 'tabs', 'button', 'field']);
const ALLOWED_FIELD_TYPES = new Set<string>(['text', 'textarea', 'number', 'checkbox', 'select']);

function containsDisallowedMarkup(text: string): boolean {
  const lower = text.toLowerCase();
  return lower.includes('<') || lower.includes('>') || lower.includes('javascript:');
}

function validateNode(node: UiNode, depth: number, counter: { count: number }): void {
  if (depth > MAX_UI_DEPTH) {
    throw new Error(__("The declarative UI schema exceeds the maximum depth (8)."));
  }
  counter.count += 1;
  if (counter.count > MAX_UI_NODES) {
    throw new Error(__("The declarative UI schema exceeds the maximum node count (200)."));
  }
  if (!node || typeof node !== 'object' || typeof node.id !== 'string' || !node.id || containsDisallowedMarkup(node.id)) {
    throw new Error(__("Invalid node ID."));
  }
  if (node.label != null && (typeof node.label !== 'string' || containsDisallowedMarkup(node.label))) {
    throw new Error(__("Labels must not contain HTML/JavaScript."));
  }
  if (!ALLOWED_KINDS.has(node.kind)) {
    throw new Error(__("Node kind '{{value1}}' is not part of schema v1.", { value1: node.kind }));
  }
  if ((node.kind === 'table' || node.kind === 'list') && node.page_size != null) {
    if (!Number.isInteger(node.page_size) || node.page_size <= 0 || node.page_size > MAX_UI_PAGE_SIZE) {
      throw new Error(__("page_size exceeds the limit of 100."));
    }
  }
  for (const values of [node.columns, node.options]) {
    if (values !== undefined && (!Array.isArray(values) || values.some(value => typeof value !== 'string'))) {
      throw new Error(__("Columns and options must be string arrays."));
    }
  }
  if (node.rows !== undefined) validateUiRows(node.rows);
  if (node.data_action != null && (typeof node.data_action !== 'string' || !node.data_action || containsDisallowedMarkup(node.data_action))) {
    throw new Error(__("Invalid data action."));
  }
  if (node.children !== undefined && !Array.isArray(node.children)) throw new Error(__("Invalid node children."));
  if (node.kind === 'field') {
    const ft = node.field_type ?? 'text';
    if (!ALLOWED_FIELD_TYPES.has(ft)) {
      throw new Error(__("Field type '{{value1}}' is prohibited or unsupported.", { value1: ft }));
    }
  }
  if (node.kind === 'button' && !node.action_id) {
    throw new Error(__("Buttons must have an action_id."));
  }
  for (const child of node.children ?? []) {
    validateNode(child, depth + 1, counter);
  }
}

export function validateUiRows(raw: unknown): UiRow[] {
  if (!Array.isArray(raw) || raw.length > MAX_UI_PAGE_SIZE || raw.some(row =>
    !row || typeof row !== 'object' || Array.isArray(row) || Object.values(row).some(value =>
      value !== null && typeof value !== 'string' && typeof value !== 'boolean' &&
      !(typeof value === 'number' && Number.isFinite(value)),
    ),
  )) throw new Error(__("Data must contain at most 100 rows of text, finite numbers, booleans or null."));
  return raw as UiRow[];
}

export function parseUiDataResponse(raw: unknown): { rows: UiRow[]; total?: number } {
  // Actions may use the standard PluginRunResult envelope or return data directly.
  const envelope = raw && typeof raw === 'object' ? raw as Record<string, unknown> : null;
  if (envelope?.success === false) throw new Error(typeof envelope.error === 'string' ? envelope.error : __("The plugin action failed."));
  const data = envelope && 'data' in envelope ? envelope.data : raw;
  if (Array.isArray(data)) return { rows: validateUiRows(data) };
  if (!data || typeof data !== 'object') throw new Error(__("The action must return rows or items."));
  const object = data as Record<string, unknown>;
  const rows = validateUiRows(object.rows ?? object.items);
  if (object.total !== undefined && (!Number.isSafeInteger(object.total) || Number(object.total) < rows.length)) {
    throw new Error(__("Invalid data total."));
  }
  return { rows, total: object.total as number | undefined };
}

export function validateDeclarativeSchemaV1(raw: unknown): DeclarativeUiSchemaV1 {
  if (!raw || typeof raw !== 'object') {
    throw new Error(__("Invalid schema."));
  }
  const schema = raw as DeclarativeUiSchemaV1;
  if (typeof schema.plugin_id !== 'string' || !schema.plugin_id || containsDisallowedMarkup(schema.plugin_id)) throw new Error(__("Invalid schema."));
  if (schema.schema_version !== UI_SCHEMA_VERSION) {
    throw new Error(__("Only declarative UI schema_version 1 is supported."));
  }
  if (!Array.isArray(schema.screens) || schema.screens.length > MAX_UI_SCREENS) {
    throw new Error(__("Invalid screen list or more than 20 screens."));
  }
  const counter = { count: 0 };
  for (const screen of schema.screens) {
    if (!screen || typeof screen !== 'object' || typeof screen.id !== 'string' || !screen.id || typeof screen.title !== 'string' || containsDisallowedMarkup(screen.title) || !Array.isArray(screen.nodes)) {
      throw new Error(__("Invalid screen."));
    }
    for (const node of screen.nodes ?? []) {
      validateNode(node, 1, counter);
    }
  }
  return schema;
}

export function buildDraftKey(
  pluginId: string,
  screenId: string,
  formId: string,
  objectId: string | number | null,
  schemaVersion: number,
): string {
  return `${pluginId}::${screenId}::${formId}::${objectId ?? 'new'}::v${schemaVersion}`;
}

export class InMemoryDraftStore {
  private drafts = new Map<string, Record<string, UiDraftValue>>();

  get(key: string): Record<string, UiDraftValue> {
    return this.drafts.get(key) ?? {};
  }

  setField(key: string, fieldId: string, value: UiDraftValue): void {
    if (typeof value === 'number' && !Number.isFinite(value)) throw new Error(__("Numeric values must be finite."));
    const current = this.drafts.get(key) ?? {};
    this.drafts.set(key, { ...current, [fieldId]: value });
  }

  clear(key: string): void {
    this.drafts.delete(key);
  }
}
