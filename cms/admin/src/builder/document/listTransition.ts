type Props = Record<string, unknown>;

export function listTransition(block: string, before: Props, next: Props): Props {
  if (block !== 'core/list') return next;
  const props = { ...next };
  const context = (source: unknown) => source === 'current_term' || source === 'entry_terms';
  if (props.query_mode === 'manual' || context(props.term_source) || context(before.term_source)) {
    delete props.term_id;
    delete props.term_ids;
    delete props.taxonomy_filter;
    delete props.show_taxonomy_filter;
    if (props.query_mode === 'manual') delete props.term_source;
    if (!context(props.term_source) || props.taxonomy_key !== before.taxonomy_key) delete props.include_descendants;
  }
  return props;
}
